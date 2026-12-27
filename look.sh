set -x
P=$PWD/target/release/postyframes; mkdir -p seen w; cd w
ffmpeg -v error -y -stream_loop 3 -i ../examples/words-behind/clip.mp4 -f lavfi -i "aevalsrc='0.4*sin(2*PI*400*t)*(between(t,0.2,5)+between(t,6.5,11.8))+0.0006*(random(0)-0.5)':s=48000:d=12" -map 0:v -map 1:a -pix_fmt yuv420p -crf 14 -t 12 talk.mp4
echo '{"words": [["Open",0.2,1],["the",1,2],["old",2,3],["box",3,5],["and",6.5,7.5],["look",7.5,9],["inside.",9,11.8]], "length": 12}' > talk.json
ffmpeg -v error -y -i talk.mp4 -vf "crop=406:720:560:0,scale=1080:1920" -crf 14 -pix_fmt yuv420p phone.mp4; cp talk.json phone.json
ffmpeg -v error -y -i talk.mp4 -vf "scale=1920:1080,pad=2880:1620:480:300:color=0x1a1510,crop=912:1620:1100:0,scale=1080:1920" -crf 14 -pix_fmt yuv420p far.mp4; cp talk.json far.json
for f in "phone" "far" "wide" "up --size 1080x1920"; do set -- $f; n=$1; shift
  c=talk.mp4; [ -f $n.mp4 ] && c=$n.mp4; $P start $c -o $n.html $@ > ../seen/$n-start.txt; cp $n.html ../seen/
  $P check $n.html > ../seen/$n-check.txt; $P facts $n.html > ../seen/$n-facts.txt
  $P sheet $n.html -o ../seen/$n-sheet.png
  for t in 2 4.9 5.6 7 9; do $P still $n.html --at $t -o ../seen/$n-$t.png; done
done
cd ..; ls -l seen
