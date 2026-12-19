# Load the user's login commands in zsh's normal startup order.
if [[ -n "$_termix_user_zdotdir" && "$_termix_user_zdotdir" != "$_termix_shell_zdotdir" && -r "$_termix_user_zdotdir/.zlogin" ]]; then
    source "$_termix_user_zdotdir/.zlogin"
fi
ZDOTDIR="$_termix_shell_zdotdir"
export ZDOTDIR