import sys,tempfile,unittest,re
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'scripts'))
from character_profile import prepare,commit
class GalleryTests(unittest.TestCase):
 def test_gallery_persists_and_never_reuses_mutable_test_files(self):
  with tempfile.TemporaryDirectory()as d:
   root=Path(d).resolve();history=root/'tests';history.mkdir();profile=root/'profile';profile.mkdir();first=history/'first'/'configuration';first.mkdir(parents=True);pattern=re.compile(r'gamecg[0-9]{2}_[0-9]{2}\.cg',re.I)
   (first/'GameCG00_02.cg').write_bytes(b'gallery');(first/'chr_data01.sav').write_bytes(b'not-gallery');commit(first,profile,pattern)
   second=history/'second'/'configuration';second.mkdir(parents=True);prepare(second,profile,history,pattern)
   self.assertEqual((second/'gamecg00_02.cg').read_bytes(),b'gallery');self.assertEqual((second/'gamecg00_02.cg').stat().st_nlink,1);self.assertFalse((second/'chr_data01.sav').exists());(second/'gamecg00_02.cg').write_bytes(b'new-gallery');commit(second,profile,pattern);self.assertEqual((first/'GameCG00_02.cg').read_bytes(),b'gallery')
if __name__=='__main__':unittest.main()
