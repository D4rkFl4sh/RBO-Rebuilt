"""Preserve generated local gallery images between independent test sessions."""
import re
from character_profile import main
GALLERY = re.compile(r'gamecg[0-9]{2}_[0-9]{2}\.cg',re.I)
if __name__=='__main__':main(pattern=GALLERY,description=__doc__)
