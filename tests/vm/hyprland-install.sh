#!/bin/sh
# schedule: daytime
# needs: spare-disk
# needs: file tests/vm/configs-each-night.sh
# needs: file tests/vm/configs/flatpak.toml
# needs: file tests/vm/configs/hyprland.toml
# needs: file tests/vm/configs/limine-encrypted.toml
# needs: file tests/vm/configs/minimal.toml
# needs: file tests/vm/configs/use-flags-and-source.toml
# failure case: Hyprland's first switch stops part-way: a FAIL with the reason bunny and emerge gave, not only "didn't finish"
# Hyprland is the default desktop, and its packages come from hyproverlay,
# which changes any day. configs-each-night installs it one night in five;
# this installs it whenever it's asked, in the daytime.
CONFIG=hyprland exec sh "$HOME/configs-each-night.sh"
