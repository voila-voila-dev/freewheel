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
