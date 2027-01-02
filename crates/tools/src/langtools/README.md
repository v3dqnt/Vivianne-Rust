# langtools

Installs language servers and debug adapters into `~/.viv/tools/`, through the package manager each one publishes to (npm, go, cargo, pip, gem, dotnet, rustup). `find` looks there before PATH, so `lsp` and `dap` pick them up with no setup. Programs with no package (lua-language-server, jdtls, CodeLLDB…) are listed with where to get them and never downloaded by hand.

Used by `viv lsp list` and `viv lsp install <language|program>`.
