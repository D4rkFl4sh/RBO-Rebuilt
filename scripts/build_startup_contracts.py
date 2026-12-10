"""Verify reviewed startup anchors and map their resource candidates; read only."""
import argparse
import hashlib
import json
from pathlib import Path

import capstone
import pefile
from audit_resource_layers import pac_directory
from evaluate_real_function import SOURCE_HASH
from map_base_startup import walk_function, import_map, SWITCHES

# Every edge is an observed instruction in the identified base, not a guessed name.
CALLS = [
    (0x4715CB,0x46DBD0,'PE entry to application'),
    (0x46DD19,0x439B60,'application to initialization/main loop'),
    (0x439C67,0x438890,'archive registration'),
    (0x439C87,0x4245F0,'legacy notice dialog'),
    (0x439DF3,0x439220,'initialize selected state'),
    (0x439E3E,0x4394E0,'update/draw selected state'),
    (0x4392D5,0x402490,'state 8 boot resources'),
    (0x4396BE,0x4025F0,'state 8 boot update'),
]
CALLS += [
    (0x4392B9,0x46B900,'state 2 title load'),
    (0x43967E,0x46C330,'state 2 title draw'),
    (0x4393D0,0x438560,'state 9 movie initialize'),
    (0x439A61,0x4386B0,'state 9 movie update'),
    (0x402606,0x45FF80,'boot uses verified state-update function'),
    (0x46B925,0x46B330,'title image reader'),
    (0x46B362,0x423FD0,'image reader to resource reader'),
    (0x423D21,0x423AA0,'resource open loose/PAC resolver'),
    (0x424412,0x424310,'notice callback loads notice text'),
]

SCOPED = [0x471502,0x46DBD0,0x439B60,0x438890,0x439220,0x439410,
          0x4394E0,0x402490,0x4025F0,0x438560,0x4386B0,0x46B8A0,
          0x46B900,0x46C200,0x46C330,0x46B330,0x423FD0,0x423AA0,
          0x4245F0,0x4243E0,0x424310,0x46DD70,0x438D70]


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args()
    source=args.source.resolve(strict=True); output=args.output.resolve()
    project=Path(__file__).resolve().parents[1]
    if project/'out' not in output.parents or source.parent in output.parents:
        parser.error('New output under project/out required, outside installation')
    raw=source.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=SOURCE_HASH:
        parser.error('Wrong base hash')
    pe=pefile.PE(data=raw); base=pe.OPTIONAL_HEADER.ImageBase
    decoder=capstone.Cs(capstone.CS_ARCH_X86,capstone.CS_MODE_32);decoder.detail=True
    edges=[]
    for site,target,role in CALLS:
        ins=next(decoder.disasm(pe.get_data(site-base,15),site,count=1))
        if ins.mnemonic!='call' or ins.op_str!=hex(target):
            raise ValueError(f'Reviewed anchor failed: {site:#x} {ins.mnemonic} {ins.op_str}')
        edges.append(dict(site=hex(site),target=hex(target),role=role))
    if int.from_bytes(pe.get_data(0x489638-base,4),'little')!=8:
        raise ValueError('Unexpected initial state')
    for site,value in [(0x4396DE,9),(0x4396F4,2),(0x439A70,2)]:
        ins=next(decoder.disasm(pe.get_data(site-base,15),site,count=1))
        if ins.mnemonic!='mov' or ins.op_str!=f'dword ptr [0xd7d0cc], {value}':
            raise ValueError('Reviewed state transition changed')
    functions=[]
    for address in SCOPED:
        record,_=walk_function(pe,address,import_map(pe),decoder,switches=SWITCHES)
        if record['truncated']:
            raise ValueError('Scoped traversal truncated')
        functions.append(record)
    lookup={}
    for archive in (source.parent/'DATA').iterdir():
        if archive.suffix.lower()=='.pac':
            for entry in pac_directory(archive):
                lookup.setdefault(entry['name'].casefold(),[]).append(dict(archive=archive.name,size=entry['size']))
    resources=[]
    for name in ['CAUTION01.IMG','CAUTION02.IMG','BOOT_LOGO.IMG','BOOT_RARE01.IMG',
                 'BOOT_RARE02.IMG','TITLE.IMG','_NOTICE.TXT']:
        candidates=lookup.get(name.casefold(),[])
        if not candidates:
            raise ValueError('Missing required resource candidate '+name)
        resources.append(dict(name=name,packed_candidates=candidates))
    backgrounds=[dict(name=name,candidates=entries) for name,entries in lookup.items()
                 if name.startswith('title_bg') and name.endswith('.img')]
    pe_resources=[]
    for typ in pe.DIRECTORY_ENTRY_RESOURCE.entries:
        for item in typ.directory.entries:
            for language in item.directory.entries:
                data=language.data.struct
                pe_resources.append(dict(type=typ.id,id=item.id,language=language.id,size=data.Size,
                    sha256=hashlib.sha256(pe.get_data(data.OffsetToData,data.Size)).hexdigest()))
    if not any(r['type']==5 and r['id']==109 for r in pe_resources):
        raise ValueError('Notice dialog resource missing')
    report=dict(schema_version=1,source_sha256=SOURCE_HASH,verified_direct_edges=edges,
        initial_state=8,boot_state=8,movie_state=9,title_state=2,functions=functions,
        resources=resources,title_background_candidates=backgrounds,pe_resources=pe_resources,
        callbacks=[dict(registration='WNDCLASS in 0x46DBD0',target='0x46DD70'),
                   dict(registration='0x46DD60 stores 0x438D70 at 0x026AB018',target='0x438D70'),
                   dict(registration='DialogBoxParamA in 0x4245F0, resource 109',target='0x4243E0')],
        loader_policy='0x423AA0: loose file first, then slots 8 down to 0 for base; first match wins; archive reopen failure returns failure',
        state_edges=[dict(source=8,target=9,site='0x4396DE',condition='boot update returns 3'),
                     dict(source=8,target=2,site='0x4396F4',condition='boot update returns 2'),
                     dict(source=9,target=2,site='0x439A70',condition='movie update returns 2')],
        implementation_obligations=['Win32/COM/vtable services and callback ABI',
            'image/font/audio/video decoding and device initialization',
            'SEH/CRT constructors, timing and original input behavior',
            'runtime comparison against original pending; no claim of visible title'],
        original_unchanged=hashlib.sha256(source.read_bytes()).hexdigest()==SOURCE_HASH)
    output.mkdir(parents=True,exist_ok=False)
    (output/'startup-contracts.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f'Verified {len(edges)} direct edges, {len(functions)} scoped roots, {len(resources)} resource names and {len(backgrounds)} background candidates')


if __name__=='__main__':
    main()
