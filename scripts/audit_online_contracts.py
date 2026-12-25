"""Read-only verification of the base executable's online integration anchors."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

import capstone
import pefile
from unicorn import Uc, UC_ARCH_X86, UC_MODE_32
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ESP

from evaluate_real_function import SOURCE_HASH


# These are observed instruction boundaries for the identified base executable.
# Labels describe the verified behavior, not original function symbols.
ANCHORS = [
    (0x439E7E, "mov", "eax, dword ptr [0x26ab1d0]", "source shutdown window identity"),
    (0x439E84, "call", "edi", "source DestroyWindow shutdown boundary"),
    (0x439E86, "mov", "eax, dword ptr [0xd7d0cc]", "source shutdown continuation"),
    (0x413468, "mov", "dword ptr [esp + 0x10], 7", "source offscreen descriptor flags"),
    (0x413491, "mov", "dword ptr [esp + 0x74], 0x4040", "source video memory offscreen caps"),
    (0x4134BD, "call", "dword ptr [edx + 0x18]", "source CreateSurface offscreen call"),
    (0x4134C0, "test", "eax, eax", "source offscreen result check"),
    (0x4134EE, "call", "dword ptr [ecx + 0x18]", "source system memory fallback"),
    (0x4349BC, "call", "0x413420", "source replay preview surface allocation"),
    (0x434C02, "call", "0x413420", "source gallery surface allocation"),
    (0x46B04E, "call", "0x413420", "source renderable offscreen allocation"),
    (0x4234FB, "push", "2", "source save CREATE_ALWAYS disposition"),
    (0x423501, "push", "0x40000000", "source save GENERIC_WRITE access"),
    (0x423507, "call", "dword ptr [0x47a0ec]", "CreateFileA save wrapper"),
    (0x42350D, "mov", "ecx, eax", "source save handle result"),
    (0x40F1CC, "push", "4", "source stencil clear selector"),
    (0x40F1D3, "call", "dword ptr [ecx + 0x28]", "source stencil clear call"),
    (0x40F1D6, "test", "eax, eax", "source stencil clear result check"),
    (0x40F1D8, "mov", "dword ptr [0xa3a7b0], eax", "source stores clear HRESULT"),
    (0x40E2B3, "lea", "edx, [esp + 0x88]", "source device capability output buffer"),
    (0x40E2BE, "call", "dword ptr [ecx + 0xc]", "IDirect3DDevice7 GetCaps"),
    (0x40E2C1, "test", "eax, eax", "source capability HRESULT check"),
    (0x46C82A, "call", "dword ptr [0x47a190]", "PathRenameExtensionA source string wrapper"),
    (0x46C830, "ret", "", "source path wrapper return"),

    (0x4344AA, "push", "0xaf0358", "source local calendar destination"),
    (0x4344AF, "call", "dword ptr [0x47a13c]", "GetLocalTime during original logic update"),
    (0x434509, "mov", "ecx, dword ptr [0xaf0358]", "read sampled local calendar"),
    (0x43451A, "mov", "dword ptr [0xaf0348], ecx", "copy sampled calendar to previous record"),

    (0x413D97, "xor", "edi, edi", "zero source presentation origin"),
    (0x413E4C, "call", "dword ptr [0x47a1a4]", "ClientToScreen for presentation origin"),
    (0x413E5D, "call", "dword ptr [0x47a240]", "logical client rectangle query"),
    (0x413E8A, "call", "esi", "destination rectangle construction"),
    (0x413EA1, "call", "esi", "source rectangle construction"),
    (0x413EBE, "call", "dword ptr [ecx + 0x14]", "primary surface presentation"),

    (0x439E39, "call", "0x4370d0", "complete physical input poll before scene dispatch"),
    (0x439E3E, "call", "0x4394e0", "source scene dispatcher"),
    (0x439E4E, "mov", "eax, dword ptr [0xd7d0cc]", "read requested scene"),
    (0x439E57, "cmp", "dword ptr [0xd7d0c8], eax", "detect original scene transition"),
    (0x4398B4, "mov", "dword ptr [0xd7d0cc], 0", "stage select requests gameplay"),
    (0x43960E, "mov", "dword ptr [0xd7d0cc], 4", "title requests tavern scene"),
    (0x43934C, "call", "0x4068c0", "tavern reset on scene initialization"),
    (0x439352, "call", "0x406980", "tavern resource initialization"),
    (0x4397F2, "call", "0x408c70", "tavern scene update"),
    (0x408C75, "call", "0x408cd0", "tavern input-related update"),
    (0x408CA5, "call", "0x408b60", "tavern substate dispatcher"),
    (0x408B65, "mov", "eax, dword ptr [0x497254]", "tavern substate"),
    (0x40898D, "call", "0x404a20", "join-screen transition"),
    (0x408230, "mov", "eax, dword ptr [0x497d20]", "join-screen substate"),
    (0x40828E, "call", "0x4052f0", "poll three join slots"),
    (0x405306, "call", "0x4377b0", "read slot input mask"),
    (0x40530E, "test", "al, 0x10", "Button 1 mask"),
    (0x405313, "call", "0x404130", "original join indication"),
    (0x405321, "mov", "dword ptr [0x497d48], eax", "increment joined count"),
    (0x405326, "mov", "dword ptr [esi], 1", "mark joined slot"),
    (0x405330, "cmp", "esi, 0x497d58", "end of three join flags"),
    (0x405381, "call", "0x437720", "check held input before opening countdown"),
    (0x405389, "test", "al, 0x10", "Button 1 release guard"),
    (0x405031, "mov", "dword ptr [0x497d28], 0x78", "120-count join timer"),
    (0x404E60, "mov", "eax, dword ptr [0x497d28]", "read join countdown"),
    (0x4082DA, "call", "0x405c60", "activate joined character slots"),
    (0x405C73, "mov", "dword ptr [esi + 0x44], 1", "activate original slot state"),
    (0x405C82, "call", "0x4059f0", "initialize character selection"),
    (0x405C8A, "add", "esi, 0x1018", "advance character slot record"),
    (0x40813C, "call", "0x407320", "selection state one"),
    (0x407330, "cmp", "eax, 0x10", "character confirmation input"),
    (0x407336, "call", "0x405aa0", "selection conflict check"),
    (0x407362, "call", "0x44e720", "store character selection"),
    (0x405AAB, "je", "0x405acb", "exclude current participant from duplicate check"),
    (0x44E728, "mov", "dword ptr [ecx*4 + 0x265734c], eax", "selected index table"),
    (0x439803, "mov", "dword ptr [0xd7d0cc], 6", "tavern requests stage select"),
    (0x439892, "call", "0x45d5b0", "stage-select update"),
    (0x45D45B, "call", "0x45d290", "calculate stage flags"),
    (0x45D2A0, "call", "0x44e6b0", "check all selected players for stage"),
    (0x44E6B9, "call", "0x44e740", "read participating character identifier"),
    (0x44E6C8, "call", "0x44e680", "check per-character stage flag"),
    (0x44E6D5, "cmp", "esi, 3", "check all three slots"),
    (0x45D2C6, "call", "0x4317d0", "additional stage availability condition"),
    (0x4322F8, "mov", "dword ptr [ecx*4 + 0xae2f10], eax", "logical-to-input slot assignment"),
    (0x432314, "mov", "ecx, dword ptr [eax*4 + 0xae2f10]", "resolve logical player input"),
    (0x43779D, "mov", "eax, dword ptr [edx + 4]", "read input edge mask"),
    (0x437214, "mov", "dword ptr [0xd7c004], edi", "clear raw keyboard shortcut mask"),
    (0x437810, "mov", "edx, dword ptr [0xd7c004]", "original raw keyboard history update"),
    (0x4371ED, "mov", "dword ptr [edx + 4], ecx", "store final polled input bits"),
    (0x437770, "mov", "dword ptr [ecx + 4], esi", "original input edge write"),
    (0x43777D, "mov", "dword ptr [ecx], edx", "original input history write"),
    (0x4372EB, "mov", "dword ptr [eax + 0x114], 0x2000", "last of the 14 button flags"),
    (0x405A00, "mov", "ecx, 0xf", "tavern character index wrap at fifteen"),
    (0x44E9C5, "push", "0x598", "character record byte length"),
    (0x44E9B0, "cmp", "dword ptr [esp + 0x14], 0x100001", "base character magic"),
    (0x44EA16, "call", "0x460190", "character decryption and wrapping sum"),
    (0x44EA22, "call", "0x45f5d0", "final character integrity mask"),
    (0x44EA30, "cmp", "esi, eax", "character integrity comparison"),
    (0x45F5DB, "imul", "ecx, ecx, 0x1521e397", "character cipher RNG multiplier"),
    (0x4601B8, "xor", "ecx, eax", "decrypt record dword"),
    (0x46C0C1, "mov", "dword ptr [0x26aae70], 2", "original Start Game title case"),
    (0x44EA4B, "rep movsd", "dword ptr es:[edi], dword ptr [esi]", "copy validated character record"),
    (0x405C06, "call", "0x44e720", "cancel clears selected character index"),
    (0x406059, "call", "0x44eaa0", "original character save boundary"),
]

def check_stage_predicate(pe, base):
    """Execute only the reviewed predicate against synthetic player records."""
    cpu = Uc(UC_ARCH_X86, UC_MODE_32)
    cpu.mem_map(0x44E000, 0x1000)
    cpu.mem_write(0x44E000, pe.get_data(0x44E000 - base, 0x1000))
    cpu.mem_map(0x2657000, 0x4000)
    cpu.mem_map(0x70000000, 0x2000)
    stack, sentinel = 0x70000800, 0x70001000
    cases = [
        ("one participant eligible", [1, -1, -1], [2, 0, 0], 2, 1),
        ("second participant blocks stage", [1, 2, -1], [2, 0, 0], 2, 0),
        ("two participants eligible", [1, 2, -1], [2, 2, 0], 2, 1),
        ("third participant blocks stage", [1, 2, 3], [2, 2, 0], 2, 0),
        ("three participants eligible", [1, 2, 3], [2, 2, 2], 2, 1),
    ]
    results = []
    for name, selected, flags, stage, expected in cases:
        cpu.mem_write(0x2657000, bytes(0x4000))
        for slot in range(3):
            stride = slot * 0x598
            cpu.mem_write(0x2657C88 + stride, struct.pack("<i", selected[slot]))
            cpu.mem_write(0x26581AC + stride + stage * 4, struct.pack("<i", flags[slot]))
        cpu.mem_write(stack, struct.pack("<II", sentinel, stage))
        cpu.reg_write(UC_X86_REG_ESP, stack)
        cpu.emu_start(0x44E6B0, sentinel, count=500)
        actual = cpu.reg_read(UC_X86_REG_EAX)
        if actual != expected:
            raise ValueError(f"Stage predicate case failed: {name}: {actual} != {expected}")
        results.append({"case": name, "eligible": bool(actual)})
    return results


def check_join_slots(pe, base):
    """Bounded join routine test; the presentation notification is stubbed."""
    cpu = Uc(UC_ARCH_X86, UC_MODE_32)
    for page in (0x404000, 0x405000, 0x437000):
        cpu.mem_map(page, 0x1000)
        cpu.mem_write(page, pe.get_data(page - base, 0x1000))
    # Do not invoke the original presentation/audio call in this isolated probe.
    cpu.mem_write(0x404130, b"\xC3")
    for page, size in ((0x497000, 0x2000), (0xD7B000, 0x2000), (0x70000000, 0x2000)):
        cpu.mem_map(page, size)
    stack, sentinel = 0x70000800, 0x70001000
    table = 0x70000200
    cpu.mem_write(0xD7BFF4, struct.pack("<I", table))
    cpu.mem_write(table, struct.pack("<III", table + 16, table + 24, table + 32))
    cases = [
        ([0, 0, 0], [0x10, 0, 0], [1, 0, 0]),
        ([1, 0, 0], [0x10, 0x10, 0], [1, 1, 0]),
        ([0, 0, 0], [0x10, 0x10, 0x10], [1, 1, 1]),
        ([0, 0, 0], [0x20, 0x01, 0], [0, 0, 0]),
    ]
    for already_joined, inputs, expected in cases:
        cpu.mem_write(0x497D48, struct.pack("<IIII", sum(already_joined), *already_joined))
        for slot, mask in enumerate(inputs):
            cpu.mem_write(table + 16 + slot * 8, struct.pack("<II", 0, mask))
        cpu.mem_write(stack, struct.pack("<I", sentinel))
        cpu.reg_write(UC_X86_REG_ESP, stack)
        cpu.emu_start(0x4052F0, sentinel, count=500)
        count, *joined = struct.unpack("<IIII", cpu.mem_read(0x497D48, 16))
        if joined != expected or count != sum(expected):
            raise ValueError(f"Join case failed: {joined}, count {count}, expected {expected}")
    return len(cases)



def check_online_tavern_routing(pe, base):
    """Exercise original edge, join, release, selection and conflict routines."""
    cpu = Uc(UC_ARCH_X86, UC_MODE_32)
    for page in (0x404000, 0x405000, 0x432000, 0x437000, 0x44E000):
        cpu.mem_map(page, 0x1000)
        cpu.mem_write(page, pe.get_data(page - base, 0x1000))
    # Isolate presentation and resource initialization only.
    for address in (0x404130, 0x405E00, 0x4059F0):
        cpu.mem_write(address, b"\xC3")
    for page, size in ((0x494000, 0x5000), (0xD7B000, 0x2000),
                       (0xAE2000, 0x1000), (0x2657000, 0x4000),
                       (0x70000000, 0x2000)):
        cpu.mem_map(page, size)
    stack, sentinel = 0x70000800, 0x70001000
    table, held, history = 0x70000200, 0x70000220, 0x70000240

    def write(address, *values):
        cpu.mem_write(address, struct.pack("<" + "I" * len(values), *values))

    def read(address, count=1):
        return struct.unpack("<" + "I" * count, cpu.mem_read(address, 4 * count))

    def call(address, *args):
        write(stack, sentinel, *args)
        cpu.reg_write(UC_X86_REG_ESP, stack)
        cpu.emu_start(address, sentinel, count=1000)
        return cpu.reg_read(UC_X86_REG_EAX)

    write(0xD7BFF4, table)
    write(0xD7BFFC, held, 3)
    write(table, *(history + slot * 8 for slot in range(3)))
    for players in (2, 3):
        write(0x497D48, 0, 0, 0, 0)
        write(history, 0, 0, 0, 0, 0, 0)
        masks = [0x10 if slot < players else 0 for slot in range(3)]
        write(held, *masks)
        for slot, mask in enumerate(masks):
            write(history + slot * 8 + 4, mask)
        call(0x437750)
        assert [read(history + slot * 8, 2) for slot in range(3)] == [(mask, mask) for mask in masks]
        call(0x4052F0)
        assert read(0x497D48, 4) == (players, *[int(slot < players) for slot in range(3)])
        assert call(0x405370) == 0
        write(held, 0, 0, 0)
        for slot in range(3):
            write(history + slot * 8 + 4, 0)
        call(0x437750)
        assert read(history, 6) == (0,) * 6
        assert call(0x405370) == 1
        for slot in range(3):
            base_record = 0x494200 + slot * 0x1018
            write(base_record + 4, slot)
            write(base_record + 0x44, 0)
            write(base_record + 0x4C, 6)  # all local users selected file 07
            write(0x265734C + slot * 4, 0xFFFFFFFF)
        call(0x405C60, 0x497D4C)
        assert [read(0x494244 + slot * 0x1018)[0] for slot in range(3)] == [int(slot < players) for slot in range(3)]
        # Original conflict check rejects a duplicate local index.
        call(0x44E720, 0, 6)
        assert call(0x405AA0, 0x494200 + 0x1018) == 1
        call(0x44E720, 0, 0xFFFFFFFF)
        # Bridge presents unique virtual indices for the original check/store.
        for slot in range(players):
            record = 0x494200 + slot * 0x1018
            write(record + 0x4C, slot)
            assert call(0x405AA0, record) == 0
            call(0x44E720, slot, slot)
            write(record + 0x4C, 6)
        assert read(0x265734C, 3) == tuple(slot if slot < players else 0xFFFFFFFF for slot in range(3))
        # The original logical-to-input mapping still resolves edge bits.
        for slot in range(players):
            write(history + slot * 8 + 4, 1 << slot)
            call(0x4322F0, slot, slot)
            assert call(0x432310, slot) == 1 << slot
    return {"player_counts": [2, 3], "original_join_and_release": True,
            "occupied_selection_only": True, "duplicate_local_index_rejected": True,
            "unique_virtual_indices_accepted": True, "original_input_lookup": True}

def check_source_dispatch_transitions(pe, base):
    """Run the original dispatcher with isolated logic/draw/timer call replies."""
    cpu = Uc(UC_ARCH_X86, UC_MODE_32)
    for page in (0x439000, 0x432000, 0x434000, 0x40D000, 0x46C000,
                 0x408000, 0x45D000, 0x45C000, 0x45E000):
        cpu.mem_map(page, 0x1000)
        cpu.mem_write(page, pe.get_data(page - base, 0x1000))
    cpu.mem_map(0xD7D000, 0x1000)
    cpu.mem_map(0x70000000, 0x2000)
    stack, sentinel = 0x70000800, 0x70001000
    def reply(address, result):
        cpu.mem_write(address, b"\xb8" + struct.pack("<I", result) + b"\xc3")
        cpu.ctl_remove_cache(address, address + 6)
    for address in (0x432520, 0x434480, 0x40D360, 0x432570, 0x45CCB0,
                    0x46C330, 0x40D210, 0x45E1F0):
        reply(address, 1)
    cases = [(2, 0x46C200, 2, 4), (4, 0x408C70, 2, 6), (6, 0x45D5B0, 2, 0),
             (2, 0x46C200, 1, 2), (4, 0x408C70, 1, 4), (6, 0x45D5B0, 1, 6)]
    # Stage-select return 1 actually routes through the default (stay).
    for scene, update, result, expected in cases:
        reply(update, result)
        cpu.mem_write(0xD7D0C8, struct.pack("<II", scene, scene))
        cpu.mem_write(stack, struct.pack("<I", sentinel))
        cpu.reg_write(UC_X86_REG_ESP, stack)
        cpu.emu_start(0x4394E0, sentinel, count=200)
        actual = struct.unpack("<I", cpu.mem_read(0xD7D0CC, 4))[0]
        assert actual == expected, (scene, result, actual, expected)
    return len(cases)


def check_rng_determinism(pe, base):
    """Compare the reviewed RNG paths with identical and perturbed seeds."""
    state_address = 0x269E000
    stack, sentinel = 0x70000800, 0x70001000

    def fixture(seed_delta=0):
        cpu = Uc(UC_ARCH_X86, UC_MODE_32)
        cpu.mem_map(0x45F000, 0x1000)
        cpu.mem_write(0x45F000, pe.get_data(0x45F000 - base, 0x1000))
        cpu.mem_map(state_address, 0x1000)
        cpu.mem_map(0x70000000, 0x2000)
        for stream in range(3):
            seed = 12345 + stream * 123 + seed_delta
            cpu.mem_write(0x269EA90 + stream * 4, struct.pack("<I", seed))
            cpu.mem_write(0x269EA84 + stream * 4, struct.pack("<I", seed))
            # Exercise both observed branches of 0045F620.
            cpu.mem_write(0x269EAA8 + stream * 4, struct.pack("<I", stream % 2))
        return cpu

    def tick(cpu, stream):
        cpu.mem_write(stack, struct.pack("<II", sentinel, stream))
        cpu.reg_write(UC_X86_REG_ESP, stack)
        cpu.emu_start(0x45F620, sentinel, count=100)
        return (cpu.reg_read(UC_X86_REG_EAX), bytes(cpu.mem_read(state_address, 0x1000)))

    first, second, perturbed = fixture(), fixture(), fixture(1)
    initial = bytes(first.mem_read(state_address, 0x1000))
    expected = []
    different = False
    for call in range(192):
        stream = call % 3
        left, right, altered = tick(first, stream), tick(second, stream), tick(perturbed, stream)
        if left != right:
            raise ValueError(f"Identical RNG inputs diverged at call {call}")
        different |= left[0] != altered[0]
        expected.append(left)
    if not different:
        raise ValueError("Perturbed RNG seed did not change results")
    first.mem_write(state_address, initial)
    for call, prior in enumerate(expected):
        if tick(first, call % 3) != prior:
            raise ValueError(f"RNG state restoration diverged at call {call}")
    return {"calls_per_run": len(expected), "streams": 3,
            "equal_seed_runs_match": True, "perturbed_seed_diverges": True,
            "restored_stream_matches": True}


def check_clock_seed(pe, base):
    """Verify clock-dependent initialization using a controlled API reply."""
    imports = {(item.address, item.name) for dll in pe.DIRECTORY_ENTRY_IMPORT
               if dll.dll.lower() == b"kernel32.dll" for item in dll.imports}
    if (0x47A0D4, b"GetTickCount") not in imports:
        raise ValueError("Clock-mixed seed import changed")

    def seed(clock):
        cpu = Uc(UC_ARCH_X86, UC_MODE_32)
        for page in (0x45F000, 0x47A000, 0x269E000):
            cpu.mem_map(page, 0x1000)
        cpu.mem_write(0x45F000, pe.get_data(0x45F000 - base, 0x1000))
        cpu.mem_map(0x70000000, 0x2000)
        stack, stub, sentinel = 0x70000800, 0x70001100, 0x70001000
        # Synthetic GetTickCount API return, no Windows service executed.
        cpu.mem_write(stub, b"\xB8" + struct.pack("<I", clock) + b"\xC3")
        cpu.mem_write(0x47A0D4, struct.pack("<I", stub))
        cpu.mem_write(0x269EA78, struct.pack("<I", 12345))
        cpu.mem_write(stack, struct.pack("<I", sentinel))
        cpu.reg_write(UC_X86_REG_ESP, stack)
        cpu.emu_start(0x45F540, sentinel, count=100)
        return cpu.reg_read(UC_X86_REG_EAX)

    a, b, changed = seed(10000), seed(10000), seed(11000)
    if a != b or a == changed:
        raise ValueError("Clock-controlled seed behavior differed from expected")
    return {"same_clock_reply_matches": True, "different_clock_reply_changes_seed": True,
            "host_import": "GetTickCount"}


def check_character_cipher(pe, base):
    """Run the source cipher and checksum on five synthetic records."""
    cpu = Uc(UC_ARCH_X86, UC_MODE_32)
    for page in (0x45F000, 0x460000):
        cpu.mem_map(page, 0x1000)
        cpu.mem_write(page, pe.get_data(page - base, 0x1000))
    cpu.mem_map(0x269E000, 0x1000)
    cpu.mem_map(0x70000000, 0x3000)
    stack, sentinel, seed_ptr, data = 0x70000800, 0x70001000, 0x70002000, 0x70002100
    for initial in (0, 1, 0x1234567, 0x7fffffff, 0xffffffff):
        seed = initial
        def next_mask():
            nonlocal seed
            first = (0x3fd - seed * 0x1521e397) & 0x7fffffff
            seed = (0x3fd - first * 0x1521e397) & 0x7fffffff
            return ((first >> 15) & 0xffff) | (seed & 0x7fff0000)
        words = [(index * 0x1020304 + initial) & 0xffffffff for index in range(0x598 // 4)]
        encrypted = [word ^ next_mask() for word in words]
        checksum = (sum(words) & 0xffffffff) ^ next_mask()
        cpu.mem_write(seed_ptr, struct.pack("<I", initial))
        cpu.mem_write(data, struct.pack("<358I", *encrypted))
        cpu.mem_write(stack, struct.pack("<4I", sentinel, seed_ptr, data, 0x598))
        cpu.reg_write(UC_X86_REG_ESP, stack)
        cpu.emu_start(0x460190, sentinel, count=20000)
        actual_sum = cpu.reg_read(UC_X86_REG_EAX)
        assert bytes(cpu.mem_read(data, 0x598)) == struct.pack("<358I", *words)
        cpu.mem_write(stack, struct.pack("<2I", sentinel, seed_ptr))
        cpu.reg_write(UC_X86_REG_ESP, stack)
        cpu.emu_start(0x45F5D0, sentinel, count=100)
        assert actual_sum ^ cpu.reg_read(UC_X86_REG_EAX) == checksum
    return {"synthetic_records": 5, "source_decryption_and_integrity_match": True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", required=True, type=Path)
    args = parser.parse_args()
    data = args.source.read_bytes()
    if hashlib.sha256(data).hexdigest() != SOURCE_HASH:
        parser.error("The selected executable is not the reviewed base revision.")
    pe = pefile.PE(data=data)
    base = pe.OPTIONAL_HEADER.ImageBase
    decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    records = []
    for address, mnemonic, operands, role in ANCHORS:
        decoded = next(decoder.disasm(pe.get_data(address - base, 15), address, count=1))
        if decoded.mnemonic != mnemonic or decoded.op_str != operands:
            raise ValueError(f"Unexpected instruction at {address:08X}: {decoded.mnemonic} {decoded.op_str}")
        records.append({"address": f"{address:08X}", "role": role})
    for table, expected in (
        (0x4393DC, {2: 0x4392AF, 4: 0x439339, 6: 0x439369}),
        (0x439A90, {2: 0x4395BE, 4: 0x4397BE, 6: 0x43985E}),
    ):
        for scene, target in expected.items():
            actual = struct.unpack("<I", pe.get_data(table - base + scene * 4, 4))[0]
            if actual != target:
                raise ValueError(f"Scene {scene} dispatch changed at {table:08X}")
    print(json.dumps({"source_sha256": SOURCE_HASH, "anchors_verified": len(records),
                      "scene_dispatch_entries_verified": 6,
                      "synthetic_join_cases_verified": check_join_slots(pe, base),
                      "synthetic_stage_predicate_cases": check_stage_predicate(pe, base),
                      "online_tavern_routing": check_online_tavern_routing(pe, base),
                      "source_dispatch_transition_cases": check_source_dispatch_transitions(pe, base),
                      "rng_determinism": check_rng_determinism(pe, base),
                      "clock_seed": check_clock_seed(pe, base),
                      "character_cipher": check_character_cipher(pe, base),
                      "records": records}, indent=2))


if __name__ == "__main__":
    main()
