# Load the user's login profile in zsh's normal startup order.
if [[ -n "$_termix_user_zdotdir" && "$_termix_user_zdotdir" != "$_termix_shell_zdotdir" && -r "$_termix_user_zdotdir/.zprofile" ]]; then
    source "$_termix_user_zdotdir/.zprofile"
fi
ZDOTDIR="$_termix_shell_zdotdir"
export ZDOTDIR