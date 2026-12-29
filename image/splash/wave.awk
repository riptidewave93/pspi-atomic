BEGIN {
    pi = atan2(0, -1)
    print "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"3000\" height=\"600\"><defs><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"0\" x2=\"300\" y2=\"0\">"
    print "<stop offset=\"0\" stop-color=\"#8fd6ff\" stop-opacity=\"0\"/><stop offset=\".5\" stop-color=\"#8fd6ff\"/><stop offset=\"1\" stop-color=\"#8fd6ff\" stop-opacity=\"0\"/></linearGradient></defs>"
    split("11 8 7", height)
    split("1.3 1.7 1", size)
    split("1 -1 2", speed)
    split(".95 .55 .35", light)
    for (f = 0; f < 150; f++) {
        printf "<g transform=\"translate(%d %d)\">", f % 10 * 300, int(f / 10) * 40
        for (w = 1; w <= 3; w++) {
            printf "<polyline fill=\"none\" stroke=\"url(#g)\" stroke-width=\"2\" opacity=\"%s\" points=\"", light[w]
            for (i = 0; i <= 150; i++)
                printf "%d,%.2f ", i * 2, 20 + height[w] * sin(pi * i / 150) * sin(2 * pi * (size[w] * i / 150 - speed[w] * f / 150))
            print "\"/>"
        }
        print "</g>"
    }
    print "</svg>"
}
