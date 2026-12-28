#!/bin/bash
# Same map and inputs in osu!lazer and in Ritsu. Usage: run.sh RITSU_EXE hits|sliders
# Needs osu!lazer installed, .NET 10 and Python with Pillow (PYTHON=...). Works in target/hit-check.
set -e
exe=$(realpath "$1"); here=$(cd "$(dirname "$0")" && pwd); py=${PYTHON:-python}
root=$(cd "$here/../.." && pwd); dotnet build "$here" -c Release -v q -o "$root/target/hit-check/bin" | grep -E " error " && exit 1
mkdir -p "$root/target/hit-check"; cd "$root/target/hit-check"; lazer=$PWD/bin/HitCheck.dll
if [ "$2" = hits ]; then
  $py -X utf8 "$here/skin.py"; $py "$here/hits.py"
  w=1980:2300:20,2350:3150:100,3560:3900:20,3950:4650:100,6470:6900:20,9480:9700:20,9980:10160:20,10480:10760:20,11480:11900:20
  while read -r name skin on lit; do (
    # A profile each, so that they run side by side.
    mkdir -p "w-$name/profile"; cp -n profile/online.db "w-$name/profile/" 2>/dev/null || true
    rm -rf "lz-$name" "rs-$name"; cd "w-$name"; k=-; r=-
    [ $skin = T ] && { cp ../T.zip t.osk; k=t.osk; r=../T; }
    e=classic; [ $on = 1 ] && e=burst
    dotnet "$lazer" ../hits.osu $k ../frames.json "../lz-$name" $on $lit 0 $w </dev/null > lazer.log 2>&1
    "$exe" --capture-hits ../hits.osu $r ../frames.json "../rs-$name" $e $lit 0 $w </dev/null
    echo "$name: $(tail -1 lazer.log)" ) & done <<'L'
T-on-lit T 1 1
T-off-dark T 0 0
A-on-lit A 1 1
A-on-dark A 1 0
A-off-dark A 0 0
L
  wait
  $py -X utf8 "$here/compare_hits.py"; echo "Sheets in $PWD"
else
  mkdir -p sl; $py -X utf8 "$here/sliders.py"
  for m in nm cl; do
    x=; [ $m = cl ] && x=CL
    for g in 0 1 2 3 4 5; do (
      mkdir -p sl/$g/w-$m; cd sl/$g/w-$m; rm -rf out
      dotnet "$lazer" ../s.osu - ../frames.json out 1 0 judge 0:$(cat ../end):1 $x > ../lz-$m.log 2>&1
      "$exe" --trace ../s.osu ../frames.json $x > ../rs-$m.json ) & done; wait
  done
  $py -X utf8 "$here/compare_sliders.py"
fi
