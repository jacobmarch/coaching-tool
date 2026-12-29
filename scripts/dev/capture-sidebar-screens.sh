#!/bin/bash
# usage: capture.sh <prefix>   (app already running on DISPLAY :99 with window at 0,0)
export DISPLAY=:99
P=$1; OUT=/tmp/shots; mkdir -p $OUT
WID=$(xdotool search --onlyvisible --name "Coaching" | head -1)
xdotool windowmove $WID 0 0 windowsize $WID 1280 720 2>/dev/null
sleep 1
declare -A Y=( [home]=154 [matches]=187 [film]=220 [review]=253 [analytics]=325 [profiles]=358 [practice]=391 [notes]=463 [comps]=496 [roster]=529 [backup]=601 [settings]=634 )
for k in home matches film review analytics profiles practice notes comps roster backup settings; do
  xdotool mousemove 120 ${Y[$k]} click 1; sleep 2; xdotool mousemove 1200 700; sleep 0.5
  import -window root -crop 1280x720+0+0 $OUT/${P}_$k.png
done
echo captured
