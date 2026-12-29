# Fixtures

One second of ffmpeg's test pattern and a tone, 160x90 at 30 pictures a second, B-frames, AAC. The clock starts
again from 0 in the middle (`-output_ts_offset 95441.8`). `<codec>.packets.csv` is what `ffprobe` reads in it: kind,
shown at, decoded at (ticks of 1/90000 s), bytes.

```sh
ffmpeg -f lavfi -i testsrc2=s=160x90:r=30 -f lavfi -i sine=440:r=48000 -t 1 -c:v libx264 \
  -x264-params keyint=10:bframes=2:aud=1 -pix_fmt yuv420p -c:a aac -b:a 64k -output_ts_offset 95441.8 h264.ts
ffprobe -show_entries packet=codec_type,pts,dts,size -of csv=p=0 h264.ts | cut -d, -f1-4 > h264.packets.csv
```

`h265.ts` is the same with `libx265` and `-x265-params`.

`<codec>.pictures.txt` is a checksum of each picture ffmpeg decodes, in the order they are shown:

```sh
ffmpeg -i h264.ts -map 0:v -pix_fmt yuv420p -fps_mode passthrough -f framecrc - | grep -v '^#' \
  | awk -F, '{gsub(/ /,""); print $6}' > h264.pictures.txt
```

`flash-<codec>.ts`: five seconds as a hardware encoder sends them (a keyframe a second, no B-frame, lengths in the
headers); each second begins with 100 ms of white and of a 1 kHz tone, to measure if they stay together.

```sh
ffmpeg -f lavfi -i "color=black:s=160x90:r=30,drawbox=c=white:t=fill:enable='lt(mod(t,1),0.1)'" \
  -f lavfi -i "aevalsrc='0.5*sin(2*PI*1000*t)*lt(mod(t,1),0.1)':s=48000:d=5" -t 5 -c:v libx264 -preset veryfast \
  -x264-params keyint=30:min-keyint=30:scenecut=0:bframes=0:ref=1:aud=1:repeat-headers=1 -pix_fmt yuv420p \
  -c:a aac -b:a 96k -omit_video_pes_length 0 -f mpegts flash-h264.ts
```
