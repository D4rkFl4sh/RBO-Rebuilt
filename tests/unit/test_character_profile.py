import sys,tempfile,unittest,os
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'scripts'))
from character_profile import prepare,commit,seed_secondary
class CharacterProfileTests(unittest.TestCase):
 def test_restart_retains_commits_and_independent_historical_versions(self):
  with tempfile.TemporaryDirectory()as d:
   root=Path(d).resolve();history=root/'tests';history.mkdir();profile=root/'profile';profile.mkdir();old=history/'old'/'configuration';old.mkdir(parents=True);(old/'chr_data01.sav').write_bytes(b'created-character')
   run=history/'new'/'configuration';run.mkdir(parents=True);prepare(run,profile,history)
   self.assertEqual((run/'chr_data01.sav').read_bytes(),b'created-character');self.assertEqual((run/'chr_data01.sav').stat().st_nlink,1)
   (run/'chr_data01.sav').write_bytes(b'updated-stats');commit(run,profile)
   other=history/'next'/'configuration';other.mkdir(parents=True);prepare(other,profile,history)
   self.assertEqual((other/'chr_data01.sav').read_bytes(),b'updated-stats');self.assertEqual((old/'chr_data01.sav').read_bytes(),b'created-character')
   versions={p.read_bytes()for p in (profile/'versions').glob('*.sav')};self.assertEqual(versions,{b'created-character',b'updated-stats'})
 def test_recover_commit_left_by_crashed_runner_without_overwriting_newer_profile(self):
  with tempfile.TemporaryDirectory()as d:
   root=Path(d).resolve();history=root/'tests';history.mkdir();profile=root/'profile';profile.mkdir();(profile/'chr_data01.sav').write_bytes(b'old')
   old=history/'crashed'/'configuration';old.mkdir(parents=True);(old/'chr_data01.sav').write_bytes(b'new');os.utime(old/'chr_data01.sav',ns=(1000000000000000000,2000000000000000000))
   run=history/'new'/'configuration';run.mkdir(parents=True);prepare(run,profile,history);self.assertEqual((run/'chr_data01.sav').read_bytes(),b'new');self.assertIn(b'old',[p.read_bytes()for p in (profile/'versions').glob('*.sav')])
 def test_invalid_empty_commits_cannot_replace_persistent_character(self):
  with tempfile.TemporaryDirectory()as d:
   root=Path(d).resolve();profile=root/'profile';profile.mkdir();run=root/'run';run.mkdir();(profile/'chr_data01.sav').write_bytes(b'keep');(run/'chr_data01.sav').write_bytes(b'')
   with self.assertRaises(ValueError):commit(run,profile)
   self.assertEqual((profile/'chr_data01.sav').read_bytes(),b'keep')
 def test_three_local_profiles_keep_their_own_progress_on_reopen(self):
  with tempfile.TemporaryDirectory()as d:
   root=Path(d).resolve();history=root/'history';history.mkdir();primary=root/'characters';primary.mkdir();(primary/'chr_data15.sav').write_bytes(b'initial')
   profiles=[primary,root/'characters-player2',root/'characters-player3']
   for slot,profile in enumerate(profiles,1):
    if slot>1:profile.mkdir();seed_secondary(profile,primary)
    run=history/f'run-{slot}'/'configuration';run.mkdir(parents=True)
    if slot>1:(run.parent/'secondary-session.flag').write_text(str(slot))
    prepare(run,profile,history,secondary_slot=slot if slot>1 else None)
    (run/'chr_data15.sav').write_bytes(f'player-{slot}-progress'.encode());commit(run,profile)
   for slot,profile in enumerate(profiles,1):
    if slot>1:seed_secondary(profile,primary)
    run=history/f'reopen-{slot}'/'configuration';run.mkdir(parents=True)
    if slot>1:(run.parent/'secondary-session.flag').write_text(str(slot))
    prepare(run,profile,history,secondary_slot=slot if slot>1 else None)
    self.assertEqual((run/'chr_data15.sav').read_bytes(),f'player-{slot}-progress'.encode())
if __name__=='__main__':unittest.main()
