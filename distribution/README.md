# Distribuição do GBTheFlash

Instalações novas não incluem arquivos de jogada. O launcher cria perfis vazios ou importa pastas de save quando o runtime correspondente está presente.

O instalador coloca o port em uma subpasta GBTheFlash dentro da pasta do GTA selecionada. Ele exige game_scarlett_master.exe e não sobrescreve uma instalação existente. O ZIP completo contém a mesma pasta para instalação manual. No ZIP, abra GBTheFlash.exe e selecione a pasta do GTA.

O launcher exige Windows x64 e o Microsoft Edge WebView2 Runtime. O jogo e os drivers compatíveis são fornecidos pelo usuário.

## Compilar no Windows

Instale Rust 1.98.1 com o alvo MSVC, Visual Studio Build Tools com C++ e Windows SDK, Node.js, pnpm e Python 3.11 ou posterior. O compilador DXC deve estar no Windows SDK ou ser indicado por DXC. O compilador C# do .NET Framework 4.x é usado para o instalador.

Prepare as bibliotecas de execução autorizadas em uma pasta com a estrutura bin/D3D12, bin/dlss, bin/fsr, bin/streamline, bin/xess e bin/dlss-nr-compat/nvngx_dlssnr.dll. A biblioteca openNR deve ter o SHA-256 aceito por `engine/crates/gbtheflash-gpu/src/dlss/nr/runtime/digest.rs`. Inclua SDL3.dll, msvcp140.dll, vcruntime140.dll e vcruntime140_1.dll na pasta bin. Informe também uma pasta Python embutida com python.exe e sua biblioteca padrão e o instalador offline oficial do WebView2 x64.

Na raiz do código fonte execute

```powershell
python distribution/compilar.py --vendor-runtime "C:\\caminho\\bin" --python "C:\\caminho\\python" --webview2-offline "C:\\caminho\\MicrosoftEdgeWebView2RuntimeInstallerX64.exe" --output "C:\\caminho\\GBTheFlash-Dist"
```

A pasta de saída deve ser nova. O processo compila o runtime e a interface, gera o instalador e cria o ZIP completo. A primeira compilação baixa dependências Rust e JavaScript. Os pacotes incluem as licenças GPL do runtime e do launcher, a OFL da fonte Archivo e o aviso de terceiros. Consulte THIRD_PARTY.md antes de compartilhar os binários.

`defaults/` contém a configuração que acompanha a instalação, os bindings e a seleção inicial dos mods. A pasta `defaults/mods/` fornece os plugins e dados correspondentes; `empacotar.py` os copia para o diretório que o launcher administra.

## Configuração padrão incluída

`defaults/settings.ini`, o perfil de restauração e os padrões do F10 espelham a configuração atual do PortGB Final: 3840×2160, modo de reconstrução `quality`, ray reconstruction desligada, escala neural de 50%, estilo neural B e preservação de luminância em 50%. A resolução e os demais ajustes são editáveis pelo launcher e pelo F10. `bindings.ini` inicia com direção pelo teclado e centralização automática da câmera ativadas.

As opções de F10 são gravadas durante o jogo. Se o Windows bloquear temporariamente `settings.ini` ou `bindings.ini`, o runtime mantém a alteração ativa e reaplica apenas as chaves alteradas na próxima inicialização, preservando as demais configurações.

## Empacotar builds existentes

```powershell
python distribution/empacotar.py --runtime-build "C:\\build\\runtime\\release" --launcher-build "C:\\build\\launcher\\release" --vendor-runtime "C:\\runtime\\bin" --python "C:\\runtime\\python" --stub "C:\\build\\Installer.exe" --webview2-offline "C:\\caminho\\MicrosoftEdgeWebView2RuntimeInstallerX64.exe" --output "C:\\nova-pasta"
```

O pacote contém configurações iniciais, `bin/ultrawide/uw-options.ini` e os shaders integrados compilados pelo build. O ultrawide é integrado ao runtime. A aplicação de patches depende da versão do jogo e da resolução selecionada. Caches, registros, arquivos pessoais, executáveis do jogo e extensões opcionais ficam de fora.

Para carregar os mods, forneça também ViceHook.dll, ViceHook.ini, vise-bundle.json, vise.ini, vise_core.dll, xinput1_4.dll, d3dcompiler_47.dll, LICENSE-LivelyNPCs.txt, mfg/MFGUnlocker.dll e mfg/README.md em bin. O instalador inclui o WebView2 offline. A compilação termina com a verificação dos pacotes e gera GBTheFlash-Fontes.zip e SHA256SUMS.txt.
