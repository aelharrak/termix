# TermiX proxy: preserve the user's regular zsh environment startup.
typeset -g _termix_user_zdotdir="${TERMIX_ORIGINAL_ZDOTDIR:-$HOME}"
typeset -g _termix_shell_zdotdir="${TERMIX_ZSH_DOTDIR:-$ZDOTDIR}"
if [[ -n "$_termix_user_zdotdir" && "$_termix_user_zdotdir" != "$_termix_shell_zdotdir" && -r "$_termix_user_zdotdir/.zshenv" ]]; then
    source "$_termix_user_zdotdir/.zshenv"
fi
ZDOTDIR="$_termix_shell_zdotdir"
export ZDOTDIR