import sys,tempfile,unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'scripts'))
import replay_profile as replay
class ReplayProfileTests(unittest.TestCase):
 def test_pairs_survive_restart_and_partial_recording_cannot_replace_them(self):
  with tempfile.TemporaryDirectory()as d:
   root=Path(d).resolve();history=root/'tests';history.mkdir();profile=root/'profile';profile.mkdir();first=history/'a'/'configuration';first.mkdir(parents=True)
   (first/'Replay00.rep').write_bytes(b'input-stream');(first/'Replay00.sim').write_bytes(b'initial-state');(first/'Replay.rep').write_bytes(b'scratch')
   replay.commit(first,profile);second=history/'b'/'configuration';second.mkdir(parents=True);replay.prepare(second,profile,history)
   self.assertEqual((second/'replay00.rep').read_bytes(),b'input-stream');self.assertEqual((second/'replay00.sim').read_bytes(),b'initial-state');self.assertFalse((second/'Replay.rep').exists())
   self.assertEqual((second/'replay00.rep').stat().st_nlink,1)
   (second/'replay00.rep').write_bytes(b'partial');(second/'replay00.sim').unlink();replay.commit(second,profile)
   exported=dict(replay.export_files(profile));self.assertEqual(exported['replay00.rep'].read_bytes(),b'input-stream')
   (second/'replay00.sim').write_bytes(b'');replay.commit(second,profile)
   self.assertEqual(dict(replay.export_files(profile))['replay00.rep'].read_bytes(),b'input-stream')
   self.assertEqual((first/'Replay00.rep').read_bytes(),b'input-stream')
 def test_history_recovers_matching_pair_from_one_session_and_hash_tamper_fails(self):
  with tempfile.TemporaryDirectory()as d:
   root=Path(d).resolve();history=root/'tests';history.mkdir();profile=root/'profile';profile.mkdir()
   for name,files in [('a',{'Replay02.rep':b'input','Replay02.sim':b'state'}),('b',{'Replay03.rep':b'orphan'})]:
    f=history/name/'configuration';f.mkdir(parents=True)
    for name,content in files.items():(f/name).write_bytes(content)
   config=history/'new'/'configuration';config.mkdir(parents=True);replay.prepare(config,profile,history)
   self.assertEqual(sorted(p.name for p in config.iterdir()),['replay02.rep','replay02.sim'])
   path=dict(replay.export_files(profile))['replay02.rep'];path.write_bytes(b'changed')
   with self.assertRaises(ValueError):replay.export_files(profile)
if __name__=='__main__':unittest.main()
