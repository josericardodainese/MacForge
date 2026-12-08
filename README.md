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
- Ambientes de desenvolvimento detectados e arquivos >100 MiB em Downloads/Desktop/Documents: inventário somente leitura.
- Aplicativos e LaunchAgents/LaunchDaemons: inventário de nomes e caminhos, não determina se estão ativos.
- CPU, RAM, swap, volumes e processos em tempo real.

## Proteções e limitações
Não usa rm, sudo, exclusão permanente, limpeza automática ou alteração de serviços. O backend mantém uma lista de IDs da última análise e revalida caminho canônico, tipo regular, link único, inode, tamanho e timestamps antes da operação. Ainda existe uma janela de corrida entre verificação e chamada à Lixeira; não usar em árvores manipuladas por processos hostis. Feche os apps relacionados antes de limpar caches. Arquivos na Lixeira continuam ocupando armazenamento até esvaziá-la; contadores representam tamanho lógico dos arquivos, não espaço efetivamente recuperado em APFS. A varredura não tem limites fixos de quantidade ou profundidade nas pastas previstas; links simbólicos, outros volumes e determinados bundles são ignorados. A limpeza continua limitada a 500 arquivos por operação. Os resultados são mantidos em memória, portanto análises muito grandes podem demorar e consumir mais RAM. Permissões do macOS podem impedir acesso. Aplicativos e serviços não são removidos. Não há antivírus, desfragmentação, limpeza de RAM nem promessas de acelerar o Mac.

Documentação: https://v2.tauri.app/develop/calling-rust/ e https://docs.rs/trash/.

## Inteligência artificial (opcional)
Configure OpenAI, Anthropic, Gemini ou Ollama na barra lateral. O ID de modelo é informado manualmente. Credenciais e modelo são persistidos por provider no Keychain nativo via Security.framework (serviço `com.josericardodainese.macforge.ai`); a interface recebe apenas estado e modelo, nunca a chave armazenada. A preferência de provider (não secreta) fica no localStorage. Testar conexão executa uma requisição de geração mínima e pode gerar custo.
Cada arquivo e categoria oferece análise consultiva, com prévia e confirmação explícita. O backend reconstrói a lista a partir dos IDs da varredura, substitui a home por ~ e permite apenas componentes conhecidos, ocultando nomes arbitrários. Para grupos, padrões anonimizados são deduplicados; trata-se de uma recomendação geral, não uma classificação individual de todos os itens. O pedido transmite somente padrões de caminho, sem conteúdo, tamanho, data ou nome de usuário. Os resultados são transitórios, não são armazenados e nunca afetam seleção ou elegibilidade de limpeza. Providers externos recebem esses padrões e podem retê-los conforme suas próprias políticas; use Ollama em 127.0.0.1:11434 com modelo local se não quiser usar API externa. Não há endpoints personalizados nem descoberta automática de modelos nesta versão. Não siga recomendações de exclusão sem revisão manual.

## Proteção de aplicativos abertos
Antes de limpar, o backend consulta os processos visíveis via sysinfo, relacionando identificadores de bundles e nomes conhecidos às pastas de cache/logs, e consulta arquivos abertos com /usr/sbin/lsof. Se encontrar um processo relacionado ou não conseguir completar a checagem, interrompe a operação inteira antes de mover arquivos; repete a checagem durante lotes de limpeza. Se interromper após um lote, os itens já movidos permanecem na Lixeira, os demais continuam selecionados. Nenhum aplicativo é encerrado, nenhum sinal é enviado, e não há retomada automática. A interface apresenta aviso persistente e tenta enviar notificação nativa, dependendo das permissões do macOS. A associação de caminhos com aplicativos é heurística; processos invisíveis ao usuário, arquivos abertos após a checagem e caches de nomes não reconhecidos podem escapar da detecção. Não é garantia absoluta de ausência de uso.

## Explorador de armazenamento
A tela de arquivos grandes agrupa os resultados por pasta imediatamente abaixo de Documents, Desktop e Downloads (arquivos diretamente nessas raízes continuam visíveis). É possível navegar pelos subdiretórios, voltar pela trilha de navegação, ordenar por tamanho/quantidade/nome/data e buscar no nível atual e seus descendentes. O total agregado inclui apenas arquivos grandes identificados, não todos os arquivos da pasta. As ações individuais de IA e Finder permanecem disponíveis nos arquivos. Nenhuma pasta pode ser excluída pelo explorador.

## Descoberta de ambientes de desenvolvimento
O Smart Scan detecta ferramentas por arquivos executáveis encontrados no PATH e diretórios comuns, presença de aplicativos e raízes conhecidas de dados. Inclui Xcode, simuladores iOS, npm, Docker Desktop, Homebrew, Gradle, CocoaPods, Android Studio/SDK, pnpm, Yarn, Cargo, Maven, pip, uv, Bun, Go, Deno, SwiftPM, VS Code, Playwright, Cypress, Ollama, Colima e Composer. Não executa ferramentas nem lê seus arquivos de configuração ou credenciais. Os dados encontrados não comprovam uso atual, e caminhos personalizados fora do catálogo podem não ser detectados. Raízes de desenvolvimento são excluídas da varredura geral para evitar duplicação e manter esses artefatos somente para inspeção. O explorador agrupa os arquivos por pasta, com filtro por ambiente. Discos virtuais, SDKs e modelos podem conter dados importantes e não são classificados como descartáveis. A navegação lateral fica desabilitada durante o Smart Scan, inclusive ao atualizar a análise em outra tela.

## Descoberta de modelos e LiteLLM
O botão Buscar modelos consulta a API autenticada do provider escolhido: OpenAI e LiteLLM GET /v1/models, Anthropic GET /v1/models (paginado), Gemini GET /v1beta/models (paginado, filtrado por generateContent), Ollama local GET /api/tags. Não envia caminhos na listagem. A lista vem do provider e pode conter modelos incompatíveis com chat; teste após salvar. O ID também pode ser informado manualmente. LiteLLM usa a URL base informada, normalizada para /v1, e /chat/completions. Use HTTPS remoto ou HTTP em loopback; redirects desativados. A chave virtual do proxy (opcional se não houver autenticação), modelo e URL ficam no registro separado do Keychain; mudar a URL não reutiliza a chave anterior sem nova entrada explícita. A análise mostra o endereço do proxy antes de enviar caminhos anonimizados. Não consulta /model/info administrativo.

### Conexão em redes corporativas
Requisições HTTPS remotas respeitam a configuração de proxy do sistema e do ambiente, com certificados do sistema, validação TLS e redirecionamentos desabilitados. Ollama e LiteLLM em loopback não utilizam proxy. Use somente o valor real da chave, sem prefixo Bearer nem expressão de ambiente. A lista LiteLLM exclui modelos com modo explicitamente diferente de chat ou max_output_tokens igual a zero; aliases sem esses metadados continuam visíveis para compatibilidade. Erros HTTP não exibem corpo de resposta ou credenciais. A integração deve respeitar as permissões e políticas do gateway.

## Cancelar Smart Scan
O botão Cancelar análise solicita cancelamento cooperativo ao Rust, com identificador exclusivo da execução. O motor verifica a solicitação entre entradas de diretório, etapas de inventário e preparação dos resultados; uma chamada de I/O ou ordenação em andamento precisa terminar antes de parar. A navegação só é liberada após a resposta final. Cancelar descarta os resultados parciais e preserva o último inventário concluído (se existir); não altera arquivos e não retoma automaticamente. Uma solicitação tardia não desfaz uma análise já publicada.

## Memory Guardian
Lê o nível nativo de pressão do XNU por sysctl (normal, warning, critical ou indisponível), acompanha swap e agrupa processos pelo bundle .app externo ou executável. A soma de RAM residente (sysinfo) é aproximada e pode duplicar páginas compartilhadas, não equivale à métrica App Memory. Mantém amostras em memória por até 10 minutos (crescimento após 60 segundos; não diagnostica vazamentos). Notificações opcionais: pressão elevada sustentada por 30 segundos ou crítica por 5 segundos, com controle de repetição. Funciona enquanto o processo do MacForge estiver executando, inclusive com a janela oculta; a coleta e os alertas são feitos no Rust, independentemente do polling da interface; não instala daemon, não força encerramento, não usa purge, não modifica configurações do sistema. O histórico não é persistido e pode ser interrompido ao suspender o Mac.

## Barra de menus do macOS
O botão vermelho da janela (ou outro pedido nativo de fechamento, como Cmd+W) oculta o MacForge, mantendo o processo e o Memory Guardian ativos. Perda de foco, troca de aplicativo e minimização não acionam o fechamento para a barra de menus. Para evitar efeitos colaterais da alternância da política de ativação do macOS, o aplicativo permanece em modo Regular, inclusive com a janela oculta; o ícone pode continuar no Dock. A barra de menus oferece Abrir MacForge e Encerrar MacForge. A última opção encerra o processo e interrompe o monitoramento, assim como Cmd+Q quando a janela está aberta. Não há inicialização automática no login nem serviço independente. Uma única thread nativa atualiza um snapshot em memória a cada ciclo de aproximadamente 2,5 segundos; a interface apenas consulta o último snapshot. A preferência de alertas existente é restaurada quando a interface inicia. Notificações dependem das configurações do macOS; não fecham aplicativos. A coleta é interrompida durante suspensão do Mac.

Teste manual no macOS: abrir a janela, clicar no Finder ou em outro aplicativo, confirmar que a janela não foi ocultada e voltar por Cmd+Tab; minimizar e restaurar; clicar no botão vermelho e reabrir pelo Tray; confirmar que o monitoramento continua e que Encerrar MacForge termina o processo.

### IA no explorador
Em Armazenamento e Desenvolvimento, use IA em uma pasta, Analise pasta inteira, Analise página (até 100 entradas visíveis, inclusive filtros) ou Analise selecionados. Pastas incluem todos os descendentes inventariados, mesmo que um filtro de texto esteja ativo; a prévia informa os padrões e a quantidade efetiva. Seleções não autorizam limpeza e são reiniciadas ao mudar nível, página ou filtro. O Rust resolve IDs e pastas estritamente abaixo das raízes do inventário atual, deduplica descendentes sobrepostos e rejeita seleções inválidas. Análises focadas preservam todos os níveis do caminho com anonimização e uma lista controlada de nomes técnicos (ex.: diffdisk, basedisk, Docker.raw); nomes arbitrários continuam ocultos. A análise continua consultiva e consolidada por padrões, sem conteúdo de arquivos e sem autorização de exclusão.
