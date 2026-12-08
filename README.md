# MacForge

Utilitário local para macOS, em Tauri 2 + Rust + React. Versão experimental, sem servidor, sem telemetria, sem sudo.

## Desenvolvimento
Node.js 22+, Rust stable (pelo menos 1.92; dependências futuras podem exigir mais) e Xcode Command Line Tools. Consulte https://v2.tauri.app/start/prerequisites/.

```sh
npm install
npm run mac:dev
```

`npm run mac:build` gera .app e .dmg sem assinatura/notarização. O script gera ícones antes do build. `npm run build` valida TypeScript, `npm test` testa lógica, `cargo test --manifest-path src-tauri/Cargo.toml` testa proteções após gerar ícones.

## Escopo
- Caches e logs do usuário com 14 dias ou mais: revisão individual, sem seleção inicial, envio à Lixeira.
- Xcode DerivedData, npm cache, arquivos >100 MiB em Downloads/Desktop/Documents: inventário somente leitura.
- Aplicativos e LaunchAgents/LaunchDaemons: inventário de nomes e caminhos, não determina se estão ativos.
- CPU, RAM, swap, volumes e processos em tempo real.

## Proteções e limitações
Não usa rm, sudo, exclusão permanente, limpeza automática ou alteração de serviços. O backend mantém uma lista de IDs da última análise e revalida caminho canônico, tipo regular, link único, inode, tamanho e timestamps antes da operação. Ainda existe uma janela de corrida entre verificação e chamada à Lixeira; não usar em árvores manipuladas por processos hostis. Feche os apps relacionados antes de limpar caches. Arquivos na Lixeira continuam ocupando armazenamento até esvaziá-la; contadores representam tamanho lógico dos arquivos, não espaço efetivamente recuperado em APFS. A varredura não tem limites fixos de quantidade ou profundidade nas pastas previstas; links simbólicos, outros volumes e determinados bundles são ignorados. A limpeza continua limitada a 500 arquivos por operação. Os resultados são mantidos em memória, portanto análises muito grandes podem demorar e consumir mais RAM. Permissões do macOS podem impedir acesso. Aplicativos e serviços não são removidos. Não há antivírus, desfragmentação, limpeza de RAM nem promessas de acelerar o Mac.

Documentação: https://v2.tauri.app/develop/calling-rust/ e https://docs.rs/trash/.
