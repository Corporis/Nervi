#!/bin/sh
# TPM runs the *.tmux files at a plugin repository's root:
#   set -g @plugin 'Roy-Kid/Nerve'
# The tmux surface's entry lives in surfaces/tmux; this only hands over.
exec "$(CDPATH= cd -- "$(dirname "$0")" && pwd)/surfaces/tmux/nerve.tmux"
