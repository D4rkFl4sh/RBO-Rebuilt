import json,os,tempfile,unittest
from pathlib import Path
from prepare_build_retention import discover,prepare,read,digest
from restore_retained_build import restore,safe_path

class RetentionTests(unittest.TestCase):
 def setUp(self):
  self.temp=tempfile.TemporaryDirectory();self.addCleanup(self.temp.cleanup);self.root=Path(self.temp.name).resolve()
  (self.root/'out/launcher').mkdir(parents=True)
 def populate(self,n,selected=0):
  for i in range(n):
   folder=self.root/f'out/build-{i:02d}';(folder/'target/debug').mkdir(parents=True)
   (folder/'build-manifest.json').write_text('{}')
   f=folder/'target/debug/rbo-bounded-init.exe';f.write_bytes(b'identical-exe');os.utime(f,ns=(i*1000000000,i*1000000000))
   (folder/'target/debug/rbo_bounded_init.pdb').write_bytes(b'preserved-symbols')
  (self.root/'out/launcher/current-build.json').write_text(json.dumps(dict(build=f'out/build-{selected:02d}')))
 def test_no_archive_under_limit(self):
  self.populate(10);self.assertIsNone(prepare(self.root));self.assertFalse((self.root/'out/build-history').exists())
 def test_pins_selected_and_verifies_restore(self):
  self.populate(12);plan_path=prepare(self.root);plan=read(plan_path)
  self.assertEqual(len(plan['retained']),10);self.assertIn('out/build-00',plan['retained']);self.assertNotIn('out/build-01',plan['retained'])
  self.assertEqual(len(plan['items']),4)
  for item in plan['items']:(self.root/item['path']).unlink()
  self.assertEqual(len(discover(self.root)),10)
  self.assertEqual(restore(self.root,plan_path,'out/build-01',True),2)
  self.assertFalse((self.root/'out/build-01/target/debug/rbo-bounded-init.exe').exists())
  self.assertEqual(restore(self.root,plan_path,'out/build-01'),2)
  for item in plan['items']:
   if item['path'].startswith('out/build-01/'):self.assertEqual(digest(self.root/item['path']),item['sha256'])
 def test_corruption_preserves_loose_files(self):
  self.populate(11);p=prepare(self.root);plan=read(p);archive=self.root/plan['archive'];archive.write_bytes(b'bad')
  with self.assertRaises(ValueError):restore(self.root,p,'out/build-01')
  self.assertEqual(len(discover(self.root)),11)
 def test_restore_rejects_overwrite(self):
  self.populate(11);p=prepare(self.root);f=self.root/'out/build-01/target/debug/rbo-bounded-init.exe';f.write_bytes(b'different')
  with self.assertRaises(ValueError):restore(self.root,p,'out/build-01')
  self.assertEqual(f.read_bytes(),b'different')
 def test_rejects_outside_original_and_traversal(self):
  for path in ['../game.exe','out/../../game.exe','game.exe',str(self.root/'game.exe')]:
   with self.assertRaises(ValueError):safe_path(self.root,path)
 def test_missing_selection_aborts(self):
  self.populate(11,selected=20)
  with self.assertRaises(ValueError):prepare(self.root)
  self.assertFalse((self.root/'out/build-history').exists())
if __name__=='__main__':unittest.main()
