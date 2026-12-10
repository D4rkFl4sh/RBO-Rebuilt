"""Preserve generated local gallery images between independent test sessions."""
import re
from character_profile import main
if __name__=='__main__':main(pattern=re.compile(r'gamecg[0-9]{2}_[0-9]{2}\.cg',re.I),description=__doc__)
