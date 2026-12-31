# Package names and saved generations: bunny itself knows them, so ask it.
# Succeeds when Tab was pressed on one of those; anything else (an option, a
# file, another command) is left to _bunny.
_bunny_names() {
    local answer line word about
    local -a offers
    answer=$(command bunny tab-names -- "${(@Q)words[2,CURRENT]}" 2>/dev/null) || return 1
    for line in "${(@f)answer}"; do
        [[ -n $line ]] || continue
        word=${line%%$'\t'*}
        about=${line#*$'\t'}
        # _describe wants "word:description", so a : in the word is escaped.
        offers+=("${word//:/\\:}${about:+:$about}")
    done
    # -V keeps bunny's order: generation 10 comes after 9, not after 1.
    (( $#offers )) && _describe -V 'name' offers
    return 0
}
