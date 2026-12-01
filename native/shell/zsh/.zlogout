# Run the user's logout commands in zsh's normal shutdown order.
if [[ -n "$_termix_user_zdotdir" && "$_termix_user_zdotdir" != "$_termix_shell_zdotdir" && -r "$_termix_user_zdotdir/.zlogout" ]]; then
    source "$_termix_user_zdotdir/.zlogout"
fi