#!/bin/sh
# Builds the whole website into _site/: the home and download pages from
# site/, the Guide (mdBook) under _site/guide/, and small redirect pages at
# the Guide's old addresses (before December 2026 the Guide was the whole
# site), so old links keep working. Used by .github/workflows/guide.yml;
# run it yourself to look at the site:
#   tools/build-site.sh && python3 -m http.server -d _site 8000
set -eu
cd "$(dirname "$0")/.."
rm -rf _site
mkdir -p _site/fonts
cp site/*.html site/*.css site/*.svg site/*.png site/*.jpg site/*.js _site/
cp docs/guide/theme/fonts/*.woff2 docs/guide/theme/fonts/OFL-Geist.txt _site/fonts/
mdbook build docs/guide -d "$PWD/_site/guide"

# Old Guide addresses: one tiny page each that moves you to the new one.
cd _site/guide
find . -name '*.html' ! -name 'index.html' ! -name '404.html' ! -name 'print.html' \
    ! -name 'toc.html' | while read -r page; do
    page=${page#./}
    depth=$(printf '%s' "$page" | tr -cd '/' | wc -c)
    up=""
    i=0
    while [ "$i" -lt "$depth" ]; do up="../$up"; i=$((i + 1)); done
    mkdir -p "../$(dirname "$page")"
    cat > "../$page" <<HTML
<!doctype html>
<meta charset="utf-8">
<title>Moved to the Guide</title>
<link rel="canonical" href="${up}guide/$page">
<meta http-equiv="refresh" content="0; url=${up}guide/$page">
<p>This page moved: <a href="${up}guide/$page">the Guide</a>.</p>
HTML
done
echo "Built the website in _site/."
