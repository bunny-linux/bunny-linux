#!/bin/sh
# Guide only (roadmap fix 30): the table of contents grouped by job (Your
# desktop; Everyday tasks as Software, Keeping it healthy, Hardware, System
# and security, Gentoo's way of building, More than one computer; Going
# further as Reference, and Moving and testing). No page changes place on
# disk or name, so every link and bookmark still works; bunny is unchanged.
# The Guide itself is built and checked on GitHub's machines ("Build the
# guide": mdBook, and every page says where you are).
. "$HOME/lib.sh"

section "bunny is unchanged"
b --version
expect "bunny --version runs" "bunny"
refuse "no panic" "panicked at"

section "the Guide page names bunny prints still exist"
# bunny hardware names the "Set up your graphics card" page; it kept its
# title (only its place in the list changed).
b hardware
status_is "bunny hardware runs" 0
refuse "no panic" "panicked at"
refuse "it names no old page" "Graphics cards and CPU features\" page"

look "On this PR, the 'Build the guide' check is green, with the step 'Every page says where you are'"
look "In the built Guide, Everyday tasks shows six groups, folded; the group of the page you're on is open, and each arrow opens its group"
finish
