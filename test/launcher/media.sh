#!/bin/bash
# Renders the music player and the Videos list from fake files, plays through the fake mpv in bin/ and checks its queue.
set -eu
export PATH=/test/bin:$PATH SDL_VIDEODRIVER=offscreen PSPI_ROOT=/tmp/root XDG_CONFIG_HOME=/tmp/config XDG_CACHE_HOME=/tmp/cache XDG_RUNTIME_DIR=/tmp
bin=/src/target/container/release/pspi-launcher
data=$PSPI_ROOT/var/mnt/data
index=$XDG_CACHE_HOME/pspi-launcher
failed=0

printf '#!/bin/sh\nprintf "%%s\\n" "$@" > /tmp/launched\ngrep -qx closed /tmp/mpv.log && : > /tmp/music || echo playing > /tmp/music\n' > /tmp/video
chmod +x /tmp/video
sed 's|/usr/libexec/pspi/video|/tmp/video|' /src/config.toml > /tmp/media.toml

# Renders screen $1 after keys $2. The saved queue goes first unless $3 is keep.
shot() {
    rm -f /tmp/launched /tmp/mpv.log
    if [ "${3:-}" != keep ]; then
        rm -f "$index/queue" "$index/order" "$index/position"
    fi
    if $bin --config /tmp/media.toml --month 7 --frames $((${#2} * 10 + 60)) --keys "$2" --screenshot "/out/$1.png" 2> "/out/$1.log"; then
        echo "rendered /out/$1.png"
    else
        echo "FAIL: $1 exited $?"
        failed=1
    fi
    cp /tmp/mpv.log "/out/$1-mpv.log" 2> /dev/null || true
}

check() {
    if [ "$2" = "$3" ]; then
        echo "ok: $1"
    else
        echo "FAIL: $1, got '$2', not '$3'"
        failed=1
    fi
}

sent() {
    check "$1 sent $2 $3 times" "$(grep -cF "$2" /tmp/mpv.log || true)" "$3"
}

# The file name mpv plays, and the queue as file names.
now() {
    grep '^now' /tmp/mpv.log | tail -n 1 | sed 's|.*/||'
}
queue() {
    cut -f1 "$index/queue" | sed 's|.*/||; s|\..*||' | tr '\n' ' '
}

wait=......
shot empty "r$wait"
shot empty-list "rdda$wait"
music=$data/music
mkdir -p "$music/Night Tides" "$music/Mixed" "$music/Кино" "$music/No Songs" "$data/videos/Show"
n=1
for title in "Harbor Lights" "Low Water" "Ferry Song" "Last Pier"; do
    /test/flac.py "$music/Night Tides/$n.flac" $((180 + n)) "TITLE=$title" "ARTIST=Moss Knight" "ALBUM=Night Tides" DATE=2024-05-01 "TRACKNUMBER=$n"
    n=$((n + 1))
done
/test/flac.py "$music/Night Tides/5.flac" 90 /test/backgrounds/dunes.png "TITLE=Salt" "ARTIST=Moss Knight" "ALBUM=Night Tides" DATE=2024 TRACKNUMBER=5
cp /test/backgrounds/dunes.png "$music/Night Tides/cover.png"
/test/flac.py "$music/Mixed/a.flac" 200 "TITLE=Motörhead Song" "ARTIST=Neon Ferry" "ALBUM=Paper Moons" TRACKNUMBER=2/9
/test/flac.py "$music/Mixed/b.flac" 200 /test/backgrounds/dunes.png "TITLE=Glass" "ARTIST=The Tides" "ALBUM=Paper Moons" TRACKNUMBER=1/9
/test/flac.py "$music/Кино/v.flac" 288 "TITLE=Группа крови" "ARTIST=Кино" "ALBUM=Группа крови" DATE=1988
touch "$music/Loose Track.OGG" "$music/Broken \"one\".mp3" "$music/._Loose Track.OGG" "$data/videos/Show/Episode 1.mkv" "$data/videos/A Film.mp4" "$data/videos/A Film.srt"

shot menu "r$wait$wait"
check "the index has every song" "$(wc -l < "$index/music.tsv")" 10
check "a song without tags" "$(grep 'Loose Track' "$index/music.tsv" | cut -f5,6,8)" "Loose Track	Unknown artist	music"
stamp=$(stat -c %i "$index/music.tsv")
shot artists "rda$wait"
shot albums "rdda$wait$wait$wait"
shot album "rddada$wait"
shot songs "rddda$wait"
shot folders "rdddda$wait"
check "an unchanged library is not read again" "$(stat -c %i "$index/music.tsv")" "$stamp"

album=rddadd
shot playing "${album}aa$wait$wait$wait$wait"
check "the album plays in order" "$(queue)" "1 2 3 4 5 "
check "mpv plays the first song" "$(sed -n 's/^now //p' /tmp/mpv.log | tail -n 1 | sed 's|.*/||')" 1.flac
check "mpv ended with the launcher" "$(tail -n 1 /tmp/mpv.log)" closed
shot next "${album}aa$wait>$wait"
check "R plays the second song" "$(now)" 2.flac
shot jump "${album}aa${wait}dda$wait"
check "Cross plays the chosen song" "$(now)" 3.flac
shot paused "${album}aa${wait}a$wait"
sent paused '"cycle","pause"' 1
shot restored "ra$wait" keep
check "nothing plays after a restart" "$(test -e /tmp/mpv.log && echo mpv || echo silent)" silent
shot resumed "ras$wait" keep
sent resumed '"seek",6' 1
shot shuffle "${album}ay$wait"
check "shuffle keeps every song" "$(queue | xargs -n 1 | sort | xargs)" "1 2 3 4 5"
check "shuffle starts at the chosen song" "$(now)" 1.flac
shot options "${album}aa${wait}x$wait"
shot add "${album}aa${wait}bbdx"
shot next-up "${album}aa${wait}bbdxa$wait"
check "Play Next goes behind the current song" "$(queue)" "1 b a 2 3 4 5 "
check "the current song plays on" "$(now)" 1.flac
sent next-up '"playlist-play-index"' 1
shot stay "${album}aa${wait}bbbbl$wait"
sent stay '"cycle","pause"' 0

for i in $(seq 1500); do
    printf '%s\t1\t1\t1\tSong %s\tArtist\t\tBig\t\t0\t%s\t200\n' "/none/$i.mp3" "$i" "$i"
done >> "$index/music.tsv"
shot gone "r$wait$wait$wait"
check "deleted songs leave the index" "$(wc -l < "$index/music.tsv")" 10

shot search "rddddda${wait}ddrrrra$wait"
shot results "rddddda${wait}ddrrrras$wait"
shot videos "rr$wait"
shot film "${album}aa${wait}bbbrda$wait"
check "the film" "$(cat /tmp/launched)" "$data/videos/A Film.mp4"
check "no music under the film" "$(cat /tmp/music)" ""
exit $failed
