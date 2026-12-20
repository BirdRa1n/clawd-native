# Etapa 1: pet de teste nativo no macOS

> **Para agentes:** execute uma tarefa por vez, com teste antes do código. Se tiver as skills superpowers, use `superpowers:executing-plans` ou `superpowers:subagent-driven-development`. Marque os passos com `[x]`.

**Objetivo:** provar que um pet nativo em Rust anima, segue o cursor e aceita arraste dentro das metas de consumo.

**Arquitetura:** um conversor transforma o SVG em camadas e linhas do tempo. Uma janela nativa desenha com Core Animation; outra, transparente e do tamanho do corpo, recebe o mouse. Cálculos ficam em um módulo puro, sem macOS.

**Tecnologias:** Rust 1.100.1, resvg 0.51.0, roxmltree 0.21.3, serde_json 1.0.157, objc2 0.6.5, objc2-app-kit, objc2-foundation e objc2-quartz-core 0.3.2, GPUI 0.3.0 (só na tarefa 7).

**Especificação:** [arquitetura](../03-arquitetura.md), [funcionalidades WIN e ANIM](../01-funcionalidades.md).

## Regras gerais

- Nenhuma arte do original. O personagem de teste é desenhado aqui.
- Fixar versões com `=` no `Cargo.toml` e guardar o `Cargo.lock`.
- Dados do protótipo só em `~/.clawd-native/`.
- Animação limitada a 24 quadros por segundo; zero animação quando oculto ou dormindo.
- `anim` não depende de macOS. Código inseguro só em `platform`.
- Metas: < 40 MB e < 5% de um núcleo animando; < 0,5% dormindo.

## Atenção na revisão

1. Monitor do pet desconectado: ele volta para uma área visível (tarefa 6).
2. SVG com recurso não suportado: aviso e imagem estática, sem travar (tarefa 2).
3. Monitores com escalas diferentes: imagem nítida e clique alinhado (tarefas 4 e 6).
4. Redução de movimento ligada no macOS: mostra o quadro inicial parado (tarefa 4).
5. Arquivo de posição corrompido: usa a posição padrão (tarefa 6).

---

### Tarefa 1: formato e cálculo da animação

**Arquivos:** criar `Cargo.toml`, `rust-toolchain.toml`, `crates/anim/Cargo.toml`, `crates/anim/src/lib.rs`, `crates/anim/tests/timeline.rs`.

**Entrega para as próximas tarefas:**

```rust
pub struct Clip { pub version: u32, pub view_box: [f64; 4], pub duration_ms: f64, pub root: Layer }
pub struct Layer { pub id: Option<String>, pub image: Option<ImageRef>, pub origin: [f64; 2],
                   pub base: Pose, pub tracks: Vec<Track>, pub children: Vec<Layer> }
pub struct ImageRef { pub file: String, pub rect: [f64; 4] }       // rect em unidades do viewBox
pub struct Pose { pub translate: [f64; 2], pub scale: [f64; 2], pub rotate_deg: f64, pub opacity: f64 }
pub struct Track { pub delay_ms: f64, pub duration_ms: f64, pub iterations: Option<f64>, // None = infinito
                   pub alternate: bool, pub fill_forwards: bool, pub keys: Vec<Key> }
pub struct Key { pub at: f64, pub pose: Pose, pub easing: Easing }  // at de 0 a 1
pub enum Easing { Linear, CubicBezier([f64; 4]), StepEnd }
pub fn sample(track: &Track, base: &Pose, t_ms: f64) -> Pose;
```

Todos os tipos usam `serde` e `Clone + PartialEq + Debug`. A ordem de aplicação é translação, rotação e escala. `visibility: hidden` vira opacidade 0.

- [ ] **Passo 1:** escrever os testes. Use uma trilha de 1000 ms, com translação de `[0,0]` a `[10,0]`:
  - `linear_midpoint`: `sample(.., 500.0).translate == [5.0, 0.0]`
  - `step_end_holds`: em 999 ms continua `[0.0, 0.0]`
  - `infinite_wraps`: em 1250 ms dá `[2.5, 0.0]`
  - `alternate_reverses`: em 1250 ms dá `[7.5, 0.0]`
  - `delay_uses_base`: com atraso de 300 ms, em 100 ms devolve `base`
  - `forwards_keeps_last`: uma repetição com `fill_forwards`, em 5000 ms dá `[10.0, 0.0]`
  - `without_forwards_returns_base`: a mesma trilha sem `fill_forwards` devolve `base`
  - `ease_in_out_is_symmetric`: com `[0.42,0,0.58,1]`, em 500 ms dá 5,0 com erro menor que 0,001
  - `json_round_trip`: salvar e ler um `Clip` devolve um valor igual
- [ ] **Passo 2:** rodar `cargo test -p anim`. Esperado: falha de compilação.
- [ ] **Passo 3:** implementar os tipos e `sample`.
- [ ] **Passo 4:** rodar `cargo test -p anim`. Esperado: 9 testes passam.
- [ ] **Passo 5:** commit `feat(anim): add clip format and timeline sampling`.

### Tarefa 2: conversor de SVG

**Arquivos:** criar `tools/svg2anim/Cargo.toml`, `tools/svg2anim/src/{lib,main,css}.rs`, `tools/svg2anim/tests/convert.rs`, `assets/test-pet/{idle,sleep}.svg`.

**Usa:** tipos da tarefa 1. **Entrega:**

```rust
pub struct Output { pub clip: anim::Clip, pub images: Vec<(String, Vec<u8>)>, pub warnings: Vec<String> }
pub fn convert(svg: &str, pixels_per_unit: f64) -> Result<Output, ConvertError>;
```

Linha de comando: `svg2anim entrada.svg --out pasta --scale 16`. Grava `clip.json` e PNGs.

Cada elemento com animação ou com os IDs `eyes-js`, `body-js`, `shadow-js` vira uma camada. Trechos parados entre camadas são desenhados juntos em um PNG pelo resvg, mantendo a ordem de empilhamento.

Aceitar: `@keyframes`, regras por classe e ID, `animation` curta e longa, várias animações por elemento, `transform-origin`, `transform-box: fill-box`, `translate/X/Y`, `scale/X/Y`, `rotate`, `opacity`, `visibility`, `linear`, `ease*`, `cubic-bezier`, `step-end`, `<use>` e `<defs>`. O resto gera aviso e fica parado. `<script>`, eventos e endereços externos são descartados com aviso.

- [ ] **Passo 1:** desenhar `idle.svg`: personagem próprio, `viewBox="0 0 64 64"`, corpo `#body-js` respirando (`scaleY` 1 → 1,03 em 3200 ms, `ease-in-out`, infinito), olhos `#eyes-js` piscando (`step-end`, 4000 ms) e sombra `#shadow-js`. `sleep.svg` é a mesma figura de olhos fechados, sem animação. Não imitar o Clawd, Calico ou Cloudling.
- [ ] **Passo 2:** escrever os testes:
  - `test_pet_layers`: o resultado de `idle.svg` tem as três camadas com ID e `warnings` vazio
  - `breathing_duration`: a trilha de `body-js` tem 3200 ms e `iterations == None`
  - `sleep_has_no_tracks`: nenhuma camada de `sleep.svg` tem trilhas
  - `first_frame_matches_resvg`: compor as camadas em t=0 difere do SVG desenhado inteiro em no máximo 1% dos pixels (tolerância de 8 por canal)
  - `script_is_dropped`: um SVG com `<script>` converte, com um aviso que contém `script`
  - `unsupported_property_is_static`: animação de `fill` gera aviso e nenhuma trilha
  - `malformed_svg_is_error`: `"<svg"` devolve `Err`, sem pânico
- [ ] **Passo 3:** rodar `cargo test -p svg2anim`. Esperado: falha.
- [ ] **Passo 4:** implementar.
- [ ] **Passo 5:** rodar `cargo test -p svg2anim`. Esperado: 7 testes passam.
- [ ] **Passo 6:** conferir a cobertura nos SVGs do original **sem gravar nada**: criar a opção `--check <pasta>`, que só imprime avisos por arquivo. Rodar em `../clawd-on-desk/assets/svg` e anotar em `docs/medicoes.md` quantos convertem sem aviso.
- [ ] **Passo 7:** commit `feat(svg2anim): convert animated SVG into layered clips`.

### Tarefa 3: janela transparente

**Arquivos:** criar `crates/platform/Cargo.toml`, `crates/platform/src/lib.rs`, `crates/platform/src/macos/{mod,panel}.rs`, `apps/prototype/Cargo.toml`, `apps/prototype/src/main.rs`.

**Entrega:**

```rust
pub struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 } // pontos, origem no canto superior esquerdo do monitor principal
pub struct PetPanel;                                             // só na thread principal
impl PetPanel {
    pub fn new(mtm: MainThreadMarker, frame: Rect) -> Self;
    pub fn show(&self); pub fn hide(&self); pub fn set_frame(&self, frame: Rect);
}
pub fn flip_y(rect: Rect, primary_height: f64) -> Rect;          // converte para as coordenadas do AppKit
```

Configuração: `NSPanel` sem borda, `NonactivatingPanel`, fundo transparente, sem sombra, nível `NSScreenSaverWindowLevel` (o usado pelo original), `CanJoinAllSpaces | Stationary | FullScreenAuxiliary | IgnoresCycle`, `ignoresMouseEvents = true`, `hidesOnDeactivate = false`. Aplicativo `Accessory`, sem ícone no Dock.

- [ ] **Passo 1:** escrever o teste `flip_y_round_trip`: `flip_y(Rect{x:10,y:20,w:100,h:50}, 900)` dá `y == 830`, e aplicar de novo devolve o original.
- [ ] **Passo 2:** rodar `cargo test -p platform`. Esperado: falha.
- [ ] **Passo 3:** implementar e fazer o protótipo mostrar a primeira imagem de `idle`.
- [ ] **Passo 4:** rodar `cargo test -p platform` e `cargo run -p prototype`. Conferir: fundo transparente, clique atravessa, o texto digitado em outro app não é interrompido, aparece em outra área de trabalho e sobre um app em tela cheia.
- [ ] **Passo 5:** commit `feat(platform): add transparent macOS pet panel`.

### Tarefa 4: tocar a animação

**Arquivos:** criar `crates/platform/src/macos/player.rs`; alterar `panel.rs` e `apps/prototype/src/main.rs`.

**Usa:** `Clip`, `Track`. **Entrega:**

```rust
pub struct KeyframeSpec { pub key_path: &'static str, pub key_times: Vec<f64>, pub values: Vec<f64>,
                          pub discrete: bool, pub duration_s: f64, pub repeat: f32, pub autoreverses: bool }
pub fn to_specs(track: &anim::Track) -> Vec<KeyframeSpec>;
impl PetPanel {
    pub fn load(&self, clip: &anim::Clip, dir: &Path) -> io::Result<()>;
    pub fn set_paused(&self, paused: bool);
    pub fn set_layer_offset(&self, id: &str, dx: f64, dy: f64);
}
```

Usar `CAKeyframeAnimation`, com `preferredFrameRateRange` de 12 a 24. `set_paused(true)` remove as animações e deixa o quadro atual; não basta esconder a janela. Trocar `contentsScale` quando a janela mudar de monitor. `set_layer_offset` move um invólucro da camada, sem interferir na animação dela.

- [ ] **Passo 1:** escrever os testes:
  - `infinite_repeat`: `iterations == None` gera `repeat == f32::INFINITY`
  - `step_end_is_discrete`: gera `discrete == true`
  - `only_changed_paths`: trilha só de opacidade gera uma especificação, com `key_path == "opacity"`
- [ ] **Passo 2:** rodar `cargo test -p platform`. Esperado: falha.
- [ ] **Passo 3:** implementar. Pausar ao ocultar, ao dormir o sistema e com *Reduzir movimento* ligado.
- [ ] **Passo 4:** testar e conferir na tela: movimento contínuo, sem salto no reinício, nítido em monitor Retina e comum, e parado com *Reduzir movimento*.
- [ ] **Passo 5:** commit `feat(platform): play clips with Core Animation`.

### Tarefa 5: olhos seguem o cursor

**Arquivos:** criar `crates/anim/src/eyes.rs`, `crates/anim/tests/eyes.rs`, `crates/platform/src/macos/cursor.rs`.

**Entrega:**

```rust
pub fn eye_offset(cursor: [f64; 2], eye_center: [f64; 2], max_offset: f64) -> [f64; 2];
pub fn body_offset(eyes: [f64; 2], body_scale: f64) -> [f64; 2];
pub struct CursorMonitor; // NSEvent global + local para mouseMoved, sem consulta periódica
impl CursorMonitor { pub fn new(mtm: MainThreadMarker, on_move: impl Fn([f64; 2]) + 'static) -> Self; }
```

Mesma regra do original (`src/tick.js`, linhas 585 a 630): dentro de 300 px o deslocamento é proporcional à distância, depois é o máximo; o resultado é arredondado em passos de 0,5. Horizontal limitado a 85% do máximo e vertical a 50%, depois do arredondamento. Cursor a até 1 px do centro dá zero. Valores do teste: máximo 3 e corpo 0,33.

- [ ] **Passo 1:** escrever os testes, com olhos em `[0,0]` e máximo 3:
  - `centered`: cursor em `[0,0]` dá `[0,0]`
  - `far_right`: `[1000,0]` dá `[2.55,0]`
  - `near_is_scaled`: `[150,0]` dá `[1.5,0]`
  - `vertical_is_clamped`: `[0,1000]` dá `[0,1.5]`
  - `body_follows`: `body_offset([2.55,0], 0.33)` dá `[0.8415,0]` com erro menor que 0,001
- [ ] **Passo 2:** rodar `cargo test -p anim`. Esperado: falha.
- [ ] **Passo 3:** implementar. Só atualizar a camada quando o valor arredondado mudar; parar o monitor quando o pet dorme ou está oculto.
- [ ] **Passo 4:** rodar `cargo test -p anim` (14 testes passam) e conferir na tela.
- [ ] **Passo 5:** commit `feat(anim): follow the cursor with the eyes`.

### Tarefa 6: clique, arraste e posição

**Arquivos:** criar `crates/platform/src/placement.rs`, `crates/platform/src/macos/hit_panel.rs`, `crates/platform/tests/placement.rs`; alterar `apps/prototype/src/main.rs`.

**Entrega:**

```rust
pub struct Saved { pub x: f64, pub y: f64 }
pub fn hit_rect(pet: Rect, view_box: [f64; 4], body: [f64; 4]) -> Rect;
pub fn place(saved: Option<Saved>, size: [f64; 2], work_areas: &[Rect]) -> Rect; // work_areas[0] é o principal
pub fn load_saved(path: &Path) -> Option<Saved>;
pub fn store_saved(path: &Path, saved: &Saved) -> io::Result<()>;               // grava em temporário e renomeia
pub enum PetInput { Click, DoubleClick, RightClick, DragStart, DragMove([f64; 2]), DragEnd }
```

A segunda janela tem o tamanho do corpo, é invisível e define `ignoresMouseEvents = false`. Arraste começa após 3 px; clique duplo usa 400 ms. Sem posição salva, o pet fica no canto inferior direito, a 20 px das bordas.

- [ ] **Passo 1:** escrever os testes:
  - `hit_rect_scales`: pet 128×128, `view_box [0,0,64,64]`, corpo `[16,32,32,32]` dá `x+32, y+64, 64×64`
  - `default_corner`: área `0,0,1440×900` e pet 128×128 dá `x 1292, y 752`
  - `missing_display_returns_to_primary`: posição salva `[3000,500]` com um só monitor fica inteira dentro da área
  - `secondary_is_kept`: a mesma posição com segundo monitor em `1440,0,2560×1440` não muda
  - `corrupt_file_is_none`: arquivo com `{oops` devolve `None`
- [ ] **Passo 2:** rodar `cargo test -p platform`. Esperado: falha.
- [ ] **Passo 3:** implementar em `~/.clawd-native/prototype.json`. Reposicionar quando os monitores mudarem. Clique direito abre um menu com *Dormir/Acordar* e *Sair*; *Dormir* carrega `sleep` e pausa.
- [ ] **Passo 4:** testar e conferir: clique fora do corpo atravessa; arraste entre monitores não salta; digitar em outro app durante o clique continua funcionando; a posição volta após reabrir.
- [ ] **Passo 5:** commit `feat(platform): add hit panel, dragging and placement`.

### Tarefa 7: conviver com GPUI, medir e decidir

**Arquivos:** criar `tools/measure.sh`, `docs/medicoes.md`; alterar `apps/prototype`.

- [ ] **Passo 1:** criar `tools/measure.sh <pid> <segundos>`. Imprime a memória por `footprint <pid>` e a CPU média de um núcleo, calculada pela diferença de `ps -o cputime=` no período.
- [ ] **Passo 2:** compilar com `cargo build --release -p prototype`. Aguardar 30 s após abrir e medir 60 s, três vezes, em: animando, dormindo e oculto. Registrar modelo do Mac, versão do sistema, monitor e mediana.
- [ ] **Passo 3:** adicionar GPUI como opção `--features gpui`. O item de menu *Abrir tela de teste* cria uma janela com uma lista de 100 linhas e um campo de texto. Conferir se o pet continua animando, sem roubar foco.
- [ ] **Passo 4:** medir antes de abrir, com a tela aberta, e 1 e 10 minutos após fechar.
- [ ] **Passo 5:** decidir e escrever em `docs/03-arquitetura.md`:

| Resultado | Decisão |
|---|---|
| Metas do pet cumpridas | Seguir para as etapas 2 e 3 |
| Pet acima das metas | Investigar com Instruments; se não cumprir, rever a animação antes de seguir |
| GPUI convive e devolve a memória (até 10 MB) | Um só processo |
| GPUI convive, mas retém memória | Telas em processo separado, encerrado ao fechar |
| GPUI não convive com o pet | Processo separado; se ainda falhar, testar Slint |

- [ ] **Passo 6:** rodar `cargo test --workspace`, `cargo fmt --check` e `cargo clippy --workspace -- -D warnings`. Esperado: tudo passa.
- [ ] **Passo 7:** atualizar `CONTINUAR-AQUI.md`, escrever `docs/etapas/etapa-02.md` e fazer commit `docs: record prototype results`.

## Fora desta etapa

Hooks, estados reais, temas, modo mini, balões e configurações. Tela cheia, manter tamanho, encostar nas bordas e o restante da área WIN entram na etapa 3. Windows entra na 6 e Linux na 11.
