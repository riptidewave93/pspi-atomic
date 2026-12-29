# Music and Videos

Both use mpv. Copy files to `music` and `videos` on the data partition, in folders if you like. The launcher looks for new files each time you open the category, and after USB Storage.

## Music

The Music category has Now Playing, Artists, Albums, Songs, Folders and Search. Choosing a song plays its list from there and opens Now Playing. Choosing one from Search plays its album.

| Button | Lists | Now Playing |
| --- | --- | --- |
| Up and Down | Move, held jumps by letter in long lists | Move in the queue |
| Left and Right | Back and open | 10 seconds |
| Cross | Open or play | Pause, or play the selected song |
| Circle | Back | Back, the music plays on |
| Triangle | Shuffle this list | Shuffle on and off |
| Square | Play Next, Add to Queue | Repeat, Shuffle, Remove |
| L and R | Previous and next song | Same |
| Start | Pause | Same |

L, R and Start also work in the rest of the launcher. L first goes to the start of the song after 3 seconds. On a touch screen, tap a row, the cover to pause, the progress bar to seek, and the top edge to go back.

Music plays on in the menus, in the browser and with the screen off. A game, a video or USB Storage stops it. The queue and the position stay, also after a restart, and Start plays on from there.

Files: mp3, m4a, aac, flac, ogg, opus and wav. Names come from the tags, else from the file and folder names. The cover is `cover`, `folder` or `front` as `.jpg` or `.png` next to the song, else the picture in the file. Now Playing takes its color from the cover, and the waves run faster while music plays.

How it works:

* `launcher/src/library.rs` reads tags with `lofty` on a thread of its own at the lowest priority, and only for new or changed files. The index is `~/.cache/pspi-launcher/music.tsv`. Search compares names without accents and in Latin letters, through `deunicode`.
* `launcher/src/music.rs` starts one mpv without a window and controls it over a socket on its stdin. The launcher owns the queue and copies each change to mpv's playlist, so mpv goes on alone while the browser covers the launcher. mpv quits at the end of the queue and when the socket closes, so it never outlives the launcher.
* `launcher/src/player.rs` draws the lists, Now Playing and Search.
* The font has Latin, Greek and Cyrillic letters. Chinese, Japanese and Korean names show as `?` for now.

## Videos

| Button | Action |
| --- | --- |
| Cross or Start | Pause |
| Circle or Home | Back to the launcher, the video resumes there next time |
| Left and Right | 10 seconds |
| Up and Down | 1 minute |
| L and R | Previous and next chapter |
| Triangle | Shows the progress |
| Square | Next subtitles |
| Select | Next audio track |

`/usr/libexec/pspi/video` runs mpv with the settings in `/usr/share/pspi/mpv`. `scripts/pspi.lua` there draws the progress and keeps the screen from dimming while a video plays.

Files: mp4, mkv, webm, avi, mov and m4v.

## Decoding

Fedora's FFmpeg has no H.264 or HEVC decoder. The image adds `libavcodec-freeworld` from RPM Fusion for both, in one layer of `image/Containerfile`.

H.264 decodes on the CM4's hardware through `h264_v4l2m2m`, and in software if that fails. Everything else is software. CPU use of the whole player on a CM4, for 30 fps test clips, in percent of one of the four cores:

| Video | Software | Hardware |
| --- | --- | --- |
| H.264 720p | 70% | 25% |
| H.264 1080p | 109% | 41% |
| HEVC 720p | 90% | not used |

Decoding itself costs almost nothing in hardware. The rest is mpv copying each frame through the CPU, because Fedora's FFmpeg cannot hand the decoder's buffers to the GPU. The Raspberry Pi FFmpeg patches add that, and support for the CM4's HEVC decoder. For the longest battery life use H.264 at 720p or less, since the screen is 800x480.

The kernel argument `cma=256M` makes room for the decoder's buffers. With the default 64 MB, starting a video soon after another failed to get them.

The first video after a boot takes about 8 seconds to appear, later ones about 3. mpv draws with Vulkan. OpenGL starts about 2 seconds faster, but took 43% of a core at 720p and 80% at 1080p in the same hardware decoding test.
