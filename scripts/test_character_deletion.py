import tempfile,unittest
from pathlib import Path
import character_profile as p

class DeletionPersistence(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup)
  self.root=Path(self.tmp.name).resolve();self.profile=self.root/'profile';self.history=self.root/'history';self.config=self.root/'current'
  for d in [self.profile,self.history,self.config]:d.mkdir()
  old=self.history/'old'/'configuration';old.mkdir(parents=True)
  (old/'chr_data01.sav').write_bytes(b'old historical character')
  (self.config/'chr_data01.sav').write_bytes(b'accepted character')
  (self.config/'chr_data02.sav').write_bytes(b'other character')
  p.commit(self.config,self.profile)
 def test_deleted_slot_is_backed_up_and_never_bootstrapped_from_history(self):
  (self.config/'.chr-deleted01.flag').write_bytes(b'1');(self.config/'chr_data01.sav').unlink()
  result=p.commit(self.config,self.profile)
  self.assertEqual(result['deleted'],['chr_data01.sav']);self.assertFalse((self.profile/'chr_data01.sav').exists())
  self.assertTrue(any(x.read_bytes()==b'accepted character'for x in (self.profile/'versions').glob('chr_data01-*')))
  next_run=self.root/'next';next_run.mkdir();p.prepare(next_run,self.profile,self.history)
  self.assertFalse((next_run/'chr_data01.sav').exists());self.assertEqual((next_run/'.chr-deleted01.flag').read_bytes(),b'1')
  self.assertEqual((next_run/'chr_data02.sav').read_bytes(),b'other character')
 def test_recreated_slot_clears_profile_tombstone(self):
  (self.config/'.chr-deleted01.flag').write_bytes(b'1');(self.config/'chr_data01.sav').unlink();p.commit(self.config,self.profile)
  (self.config/'chr_data01.sav').write_bytes(b'new character');p.commit(self.config,self.profile)
  self.assertFalse((self.profile/'.chr-deleted01.flag').exists());self.assertEqual((self.profile/'chr_data01.sav').read_bytes(),b'new character')
 def test_failed_deletion_marker_does_not_remove_existing_slot(self):
  (self.config/'.chr-deleted01.flag').write_bytes(b'1');self.assertEqual(p.commit(self.config,self.profile)['deleted'],[])
  self.assertEqual((self.profile/'chr_data01.sav').read_bytes(),b'accepted character')
 def test_invalid_marker_aborts_without_removing_character(self):
  (self.config/'.chr-deleted01.flag').write_bytes(b'bad')
  with self.assertRaises(ValueError):p.commit(self.config,self.profile)
  self.assertTrue((self.profile/'chr_data01.sav').exists())
 def test_portable_export_keeps_local_deletions_and_existing_portable_characters(self):
  from build_portable import character_exports
  target=self.root/'portable';target.mkdir();(target/'.chr-deleted02.flag').write_bytes(b'1')
  self.assertNotIn('chr_data02.sav',[name for name,_ in character_exports(self.profile,target)])
  (self.profile/'.chr-deleted01.flag').write_bytes(b'1');(self.profile/'chr_data01.sav').unlink()
  self.assertIn('.chr-deleted01.flag',[name for name,_ in character_exports(self.profile,target)])
  (target/'chr_data01.sav').write_bytes(b'portable user character')
  self.assertNotIn('.chr-deleted01.flag',[name for name,_ in character_exports(self.profile,target)])
  self.assertEqual((target/'chr_data01.sav').read_bytes(),b'portable user character')
if __name__=='__main__':unittest.main()
