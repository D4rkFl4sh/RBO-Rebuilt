# The third component is a decimal digit sequence. Trailing zeroes do not
# affect precedence, but the original string remains the release tag.
function Get-RboVersionOrderKey([string]$version){
 if($version -cnotmatch '^(0|[1-9][0-9]{0,19})\.(0|[1-9][0-9]{0,19})\.(0|[1-9][0-9]{0,19})$'){
  throw 'Invalid RBO-Rebuilt version.'
 }
 return $Matches[1].PadLeft(20,'0')+'.'+$Matches[2].PadLeft(20,'0')+'.'+$Matches[3].TrimEnd('0')
}
