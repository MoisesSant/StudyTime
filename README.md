# Study Time

Aplicativo desktop nativo para **Windows**, desenvolvido em **Rust** com **GPUI**, voltado para **produtividade pessoal, planejamento diário e organização de estudos**, com sincronização bidirecional em tempo real com notas Markdown (`.md`) do **Obsidian**.

---

## O que é e para que serve

O **Study Time** funciona como um painel de foco e acompanhamento para quem organiza tarefas, metas e cronogramas de estudo dentro do **Obsidian** (ou em arquivos Markdown comuns), mas precisa de:

- Uma interface dedicada para visualizar o que é prioridade hoje sem se perder em várias notas;
- Contagem regressiva em tempo real para horários marcados;
- **Notificações nativas do Windows**, incluindo lembretes antecipados, aviso no horário exato e **alertas repetidos para tarefas atrasadas** até que sejam concluídas ou canceladas;
- Uma **Mini Janela flutuante** para manter o foco visível acima de outros aplicativos enquanto estuda ou trabalha;
- Execução discreta na **bandeja do sistema** (perto do relógio do Windows) mesmo após fechar a janela principal.

---

## Principais funcionalidades

- **Sincronização em tempo real com Obsidian (`.md`)**
  - Monitora pastas inteiras (com opção de incluir ou ignorar subpastas) e arquivos `.md` individuais.
  - Concluir (`[x]`), cancelar (`[-]`) ou reabrir (`[ ]`) uma tarefa pela interface atualiza diretamente o arquivo Markdown de origem, preservando quebras de linha, cabeçalhos YAML e comentários.
- **Organização por visões e categorias**
  - **Dashboard**: visão geral do dia, próximos prazos, atrasos e progresso recente.
  - **My Day**: seção **Daily Focus** (tarefas marcadas com estrela `☆`) e agrupamento por horário.
  - **Tasks e Categorias**: `Daily Goals`, `Weekly Goals`, `Monthly Goals`, `Studies`, `Projects` e categorias personalizadas.
  - **Progress**: histórico de ações e métricas de produtividade.
- **Lembretes e notificações do Windows**
  - Aviso configurável antes do horário (5, 15, 30 ou 60 min).
  - Notificação no minuto exato agendado.
  - Repetição automática de lembretes para tarefas atrasadas em intervalo personalizado (em minutos, a partir de 1 min) até conclusão ou cancelamento.
  - Opção para silenciar alertas por categoria.
- **Mini Janela e Bandeja do Sistema**
  - **Mini Janela (`Ctrl+M`)**: lista compacta do foco diário com opção de permanecer sempre visível (`Always on Top`).
  - **System Tray**: clicar no `X` da janela principal pode apenas ocultá-la para a bandeja, mantendo o ícone perto do relógio e os lembretes ativos.
  - Suporte a iniciar junto com o Windows e iniciar oculto na bandeja.

---

## Sintaxe suportada nos arquivos Markdown

O parser reconhece checkboxes padrão do Markdown, subtarefas por indentação e blocos de código ignorados:

```markdown
- [ ] Revisar estruturas de dados 📅 2026-12-07 ⏰ 19:00
  - [ ] Resolver 3 exercícios de árvore binária
- [x] Ler capítulo 4 @2026-12-07 @14:00
- [-] Tarefa cancelada
```

Prefixos configuráveis nas Configurações:
- `📅` / `⏰` (padrão)
- `🗓️` / `🕒`
- `@due` / `@time`
- Atalhos `@YYYY-MM-DD` e `@HH:MM`
- Propriedades **YAML (frontmatter)** no topo da nota como data/hora padrão quando a linha da tarefa não define horário próprio.

---

## Armazenamento e privacidade

- **Fonte da verdade das tarefas**: seus próprios arquivos `.md` locais.
- **Banco local auxiliar (SQLite)**: armazenado localmente em `%LOCALAPPDATA%\StudyTime\study_time.db`. Guarda apenas preferências do app, pastas monitoradas configuradas por você, categorias, itens do `Daily Focus`, histórico local de eventos e controle para não repetir notificações já enviadas no mesmo intervalo.
- **Sem telemetria ou nuvem proprietária**: o aplicativo não envia dados para servidores externos e o repositório não contém caminhos pessoais, bancos de dados, chaves ou notas privadas.

---

## Atalhos de teclado

| Atalho | Ação |
| --- | --- |
| `Ctrl + M` | Abrir ou fechar a Mini Janela |
| `Ctrl + B` | Recolher ou expandir a barra lateral |
| `F5` | Ressincronizar pastas e arquivos `.md` agora |
| `Ctrl + Q` | Encerrar o aplicativo completamente |

---

## Requisitos e como compilar (Windows)

### Pré-requisitos
- **Windows 10 ou 11** (64 bits)
- **Rust toolchain** (Edition 2024 — recomendado via [rustup](https://rustup.rs/))
- **Visual Studio Build Tools / C++ MSVC** (`link.exe`, `cvtres.exe`) e **Windows SDK** (`rc.exe`), necessários para compilar dependências nativas e embutir o ícone do aplicativo (`assets/app.ico`) via [`build.rs`](build.rs).

### Comandos

```powershell
# Executar testes unitários
cargo test

# Verificar lints com Clippy
cargo clippy --tests -- -D warnings

# Compilar e executar em modo de desenvolvimento
cargo run

# Gerar executável otimizado (release)
cargo build --release
```

> **Dica (Windows):** caso o `link.exe` não esteja no `PATH` padrão do terminal, abra o **x64 Native Tools Command Prompt for VS** (ou adicione a pasta `VC\Tools\MSVC\<versão>\bin\HostX64\x64` ao `PATH`) antes de rodar `cargo build` / `cargo run`.

---

## Estrutura do projeto

```text
StudyTime/
├── assets/                 # Ícone do executável/bandeja (app.ico) e recursos visuais SVG
├── build.rs                # Script de build para embutir recursos/ícone no Windows
├── Cargo.toml              # Dependências e metadados do pacote Rust
├── Cargo.lock              # Lockfile das dependências
└── src/
    ├── main.rs             # Ponto de entrada, janela principal, mini janela, tray e loop de background
    ├── app/                # Estado global da aplicação e ações/atalhos
    ├── domain/             # Regras de negócio (tarefas, categorias, agenda, progresso, configurações)
    ├── infrastructure/     # Parser/writer Obsidian, file watcher, SQLite, notificações e APIs Windows
    └── ui/                 # Temas, navegação, componentes reutilizáveis e views GPUI
```
