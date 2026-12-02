# Como gerar o `realistic_terrain.hmod` na sua máquina

Este guia é para **você**, no Windows, com o Horizon Launcher instalado. Ele
existe porque o build oficial (`cargo horizon-mod build`) baixa o SDK de
`github.com/horizon-rust/horizon/releases/download`, e esse repositório
responde **404** desde 25/11/2026 (ver `docs/KNOWN-ISSUES.md` §1).

> **`.hnmod` não existe mais.** O launcher 0.2.70 (17/11/2026) unificou os
> formatos em `.hmod`; o `.hnmod` antigo **não carrega** mais (0.2.79+ avisa).
> Portanto o alvo aqui é `realistic_terrain.hmod`.

---

## O comando, em resumo

```bat
py tools\build_hmod.py
```

Se `py` não existir, use `python tools\build_hmod.py`. O script faz o resto e,
no fim, diz onde o `.hmod` ficou:

```text
OK: C:\...\Realistic_Terrain\target\horizon-mod\realistic_terrain.hmod
```

---

## Por que isso funciona sem o SDK

O `cargo horizon-mod` tem um caminho alternativo documentado no próprio código
(`crates/cargo-horizon-mod/src/sdk_fetch.rs`, função `game_tree`): quando a
dependência `horizon-mod-api` do mod é um **caminho** para
`crates/horizon-mod-api` de um workspace Cargo que também contém o projeto, ele
compila contra **aquela árvore** e não baixa SDK nenhum.

O script usa exatamente isso:

1. clona a árvore do espelho público (**`rdbtCVS/horizon`**) — é a mesma que o
   `tools/sdk_parity.py` confere, e ela bate **15/15** formas de API com o que o
   `src/` usa;
2. copia este repositório para uma pasta descartável **dentro** dessa árvore,
   mudando uma única linha: o `path` do `horizon-mod-api`;
3. roda o `cargo horizon-mod build` **daquela árvore**, ali;
4. copia o `.hmod` pronto para `target\horizon-mod\` aqui.

Nada é modificado no repositório, nenhum `sdk.json` é escrito e **nenhuma
assinatura é forjada**. Tudo acontece em `target\`, que é ignorado pelo git e
pode ser apagado a qualquer momento.

---

## O que você precisa ter

| Item | Observação |
| --- | --- |
| **Python 3.9+** | No Windows, o instalador do python.org já traz o `py`. |
| **git** | <https://git-scm.com/download/win> |
| **rustup** | <https://rustup.rs> — o script instala a toolchain **1.99.1** (a que o build usa) dentro de `target\`, sem mexer na sua instalação global. |
| **Acesso à internet** | Para o clone da árvore e para o `crates.io` (o `cargo install` do próprio `cargo-horizon-mod`, se não estiver instalado). |

O launcher **não** precisa estar aberto — só precisa existir para você instalar
o `.hmod` no fim.

---

## O que esperar

O primeiro build é demorado: ele compila o **jogo** a partir do código-fonte
(é isso que substitui o SDK). Reserve **30–60 minutos** e uns **15 GB** livres em
`target\`. Os builds seguintes reaproveitam o cache.

Na tela você verá seis passos. Os mais importantes:

```text
[3/6] Checking the API this mod uses against that tree
OK: 15 API shapes match the pinned tree

[5/6] Packing the .hmod
[6/6] Collecting the result
  OK: ...\target\horizon-mod\realistic_terrain.hmod
```

### Se parar

| Mensagem | O que significa |
| --- | --- |
| `wasm standard library` / `missing required inputs` | O empacotador exige um arquivo que só o release do SDK produz. Aí o `.hmod` **realmente** não sai hoje — e o script diz isso em vez de fingir. |
| Um item de API com nome | A árvore do espelho e o pin divergiram. Rode `python tools\sdk_parity.py --pin <árvore> --strict` e me mande a saída. |
| `error: failed to get … crates-io` | Sem internet ou proxy bloqueando. |
| `rustup is required` | Instale de <https://rustup.rs> e rode de novo. |

Em qualquer caso, mande a saída inteira: ela é o que eu preciso para corrigir.

---

## Instalando o resultado

**Caminho A — pelo launcher (recomendado):** copie
`target\horizon-mod\realistic_terrain.hmod` para

```text
%APPDATA%\horizon-launcher\mods\
```

Se a pasta não existir, rode o launcher uma vez. Depois abra **Mods** e ative
*Realistic Terrain*.

**Caminho B — pelo próprio launcher, compilando daqui:** *Mods → Add from
GitHub* e cole `https://github.com/celso-abreu/Realistic_Terrain`, marcando
*turst native code*. O launcher compila o mod contra o jogo **que ele já tem
instalado**, sem passar pelo repositório 404 — se a versão do seu jogo for
compatível, esse caminho é mais rápido que o script.

> **Aviso sobre compatibilidade.** Sem a tabela de *uses* publicada, o pacote
> pode sair como **exact-build-only**: o launcher só o oferece no build exato
> `f1bb66f…`. Se ao ativar ele recusar por incompatibilidade, o caminho B (que
> compila contra o seu jogo) é o que resolve.

---

## O que eu ainda não sei (e por isso o aviso)

Nada disso foi executado com launcher de verdade: aqui não há jogo, GPU nem
conta. O que foi verificado está no `docs/WORKLOG.md` — matemática do terreno,
22 testes, render offline, e a checagem das 15 formas de API. O primeiro mundo
aberto com este `.hmod` será o primeiro teste real do mod em jogo. Se algo
aparecer (crash, bioma errado, altura estranha), o log do launcher é o que
resolve mais rápido.
