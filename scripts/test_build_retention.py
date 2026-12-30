import json,os,tempfile,unittest,shutil,subprocess
from pathlib import Path
from prepare_build_retention import discover,prepare,read,digest,rotation,prune_personal_archives
from restore_retained_build import restore,safe_path

class RetentionTests(unittest.TestCase):
 def setUp(self):
  self.temp=tempfile.TemporaryDirectory();self.addCleanup(self.temp.cleanup);self.root=Path(self.temp.name).resolve()
  (self.root/'out/launcher').mkdir(parents=True)
 def populate(self,n,selected=0):
  for i in range(n):
   folder=self.root/f'out/build-{i:02d}';(folder/'target/debug').mkdir(parents=True)
   (folder/'local-config').mkdir()
   for name in ('SystemConfig.cnf','TARanking.sav'):
    (folder/'local-config'/name).write_bytes(b'fixture')
   f=folder/'target/debug/rbo-bounded-init.exe' ;f.write_bytes(b'identical-exe');os.utime(f,ns=(i*1000000000,i*1000000000))
   (folder/'build-manifest.json').write_text(json.dumps(dict(profile='title-frame',
       product_version="1.0.0", source_data_policy="fixture",
       source_sha256=digest(f),compilation_storage={'executable_sha256':digest(f)})))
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
 def test_previous_active_survives_recompile_after_rollback(self):
  self.populate(11, selected=10)
  (self.root/'out/launcher/previous-selection.json').write_text(json.dumps({'build':'out/build-00'}))
  kept, retired = rotation(self.root)
  self.assertEqual([p.name for p in kept[:2]],['build-10','build-00'])
  self.assertEqual([p.name for p in retired],['build-01'])
 def test_corrupt_active_is_excluded_from_recovery_and_stops_rotation(self):
  self.populate(11)
  (self.root/'out/build-00/target/debug/rbo-bounded-init.exe').write_bytes(b'corrupt')
  with self.assertRaises(ValueError):
   rotation(self.root)
  kept, retired = rotation(self.root, allow_recovery=True)
  self.assertEqual(len(kept),10)
  self.assertFalse(retired)
  self.assertNotIn('build-00', [build.name for build in kept])
 @unittest.skipUnless(os.name=="nt" and shutil.which("powershell.exe"), "Windows activation")
 def test_atomic_selection_can_switch_back_and_reject_corruption(self):
  self.populate(3)
  fake_scripts=self.root/'scripts'
  fake_scripts.mkdir()
  for name in ('set_current_build.ps1','project_version.ps1'):
   shutil.copyfile(Path(__file__).with_name(name),fake_scripts/name)
  keep=self.root/'out/launcher/settings.json'
  keep.write_bytes(b'custom user settings')
  selection=self.root/'out/launcher/current-build.json'
  selection.unlink()
  def select(build):
   return subprocess.run(['powershell.exe','-NoProfile','-ExecutionPolicy','Bypass','-File',
       str(fake_scripts/'set_current_build.ps1'),'-BuildDirectory',build],capture_output=True,
       env={k:v for k,v in os.environ.items() if k.upper() != 'PSMODULEPATH'})
  result=select('out/build-01')
  self.assertEqual(result.returncode,0,result.stderr)
  self.assertEqual(read(selection)['build'],'out/build-01')
  result=select('out/build-02')
  self.assertEqual(result.returncode,0,result.stderr)
  self.assertEqual(read(selection.with_name('previous-selection.json'))['build'],'out/build-01')
  previous=selection.read_bytes()
  (self.root/'out/build-00/target/debug/rbo-bounded-init.exe').write_bytes(b'corrupt')
  self.assertNotEqual(select('out/build-00').returncode,0)
  self.assertEqual(selection.read_bytes(),previous)
  self.assertEqual(select('out/build-01').returncode,0)
  self.assertEqual(read(selection)['build'],'out/build-01')
  self.assertEqual(keep.read_bytes(),b'custom user settings')
 def test_prune_old_personal_archive_preserves_ten_active_builds(self):
  self.populate(11, selected=10)
  retired = self.root/'out/build-00'
  retired.rename(self.root/'out/personal-00')
  plan_path=prepare(self.root);plan=read(plan_path)
  archive=self.root/plan['archive']
  for item in plan['items']:(self.root/item['path']).unlink()
  self.assertEqual(len(discover(self.root)),10)
  self.assertEqual(prune_personal_archives(self.root),plan['archive_bytes'])
  self.assertFalse(archive.exists())
  self.assertTrue(plan_path.with_name('archive-retirement.json').is_file())
  self.assertEqual(len(discover(self.root)),10)
 def test_duplicate_personal_requires_retained_peer(self):
  self.populate(11,selected=10)
  old=self.root/'out/personal-00'
  (self.root/'out/build-00').rename(old)
  (old/'target/debug/rbo_bounded_init.pdb').unlink()
  plan=read(prepare(self.root,deduplicate=True))
  self.assertTrue(plan['deduplicated'])
  self.assertIsNone(plan['archive'])
  self.assertIn(plan['items'][0]['retained_copy'],plan['retained'])
  exe=old/'target/debug/rbo-bounded-init.exe'
  exe.write_bytes(b'unique')
  os.utime(exe,ns=(0,0))
  manifest=old/'build-manifest.json'
  data=read(manifest)
  data['compilation_storage']['executable_sha256']=digest(exe)
  manifest.write_text(json.dumps(data))
  self.assertTrue(read(prepare(self.root,deduplicate=True))['archive'])
 def test_missing_selection_aborts(self):
  self.populate(6,selected=20)
  with self.assertRaises(ValueError):prepare(self.root)
  self.assertFalse((self.root/'out/build-history').exists())
if __name__=='__main__':unittest.main()
