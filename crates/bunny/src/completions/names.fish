
# Package names and saved generations: bunny itself knows them, so ask it.
function __fish_bunny_names
    set -l typed (commandline -ct)
    set -l words (commandline -opc) "$typed"
    command bunny tab-names -- $words[2..-1] 2>/dev/null
end
# -k keeps bunny's order: generation 10 comes after 9, not after 1.
complete -c bunny -n "__fish_bunny_using_subcommand add remove rollback" -f -k -a "(__fish_bunny_names)"
