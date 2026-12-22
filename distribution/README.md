# Distribuição do GBTheFlash

O instalador coloca o port em uma subpasta GBTheFlash dentro da pasta do GTA selecionada. Ele exige game_scarlett_master.exe e não sobrescreve uma instalação existente. O ZIP completo contém a mesma pasta para instalação manual. No ZIP, abra GBTheFlash.exe e selecione a pasta do GTA.

O launcher exige Windows x64 e o Microsoft Edge WebView2 Runtime. O jogo e os drivers compatíveis são fornecidos pelo usuário.

## Compilar no Windows

Instale Rust 1.98.1 com o alvo MSVC, Visual Studio Build Tools com C++ e Windows SDK, Node.js, pnpm e Python 3.11 ou posterior. O compilador DXC deve estar no Windows SDK ou ser indicado por DXC. O compilador C# do .NET Framework 4.x é usado para o instalador.

Prepare as bibliotecas de execução autorizadas em uma pasta com a estrutura bin/D3D12, bin/dlss, bin/fsr, bin/streamline, bin/xess e os arquivos SDL3.dll, msvcp140.dll, vcruntime140.dll e vcruntime140_1.dll. Informe a pasta bin ao comando. Informe também uma pasta Python embutida com python.exe e sua biblioteca padrão.

Na raiz do código fonte execute

```powershell
python distribution/compilar.py --vendor-runtime "C:\\caminho\\bin" --python "C:\\caminho\\python" --output "C:\\caminho\\GBTheFlash-Dist"
```

A pasta de saída deve ser nova. O processo compila o runtime e a interface, gera o instalador e cria o ZIP completo. A primeira compilação baixa dependências Rust e JavaScript. Consulte THIRD_PARTY.md antes de compartilhar os binários.

## Empacotar builds existentes

```powershell
python distribution/empacotar.py --runtime-build "C:\\build\\runtime\\release" --launcher-build "C:\\build\\launcher\\release" --vendor-runtime "C:\\runtime\\bin" --python "C:\\runtime\\python" --stub "C:\\build\\Installer.exe" --output "C:\\nova-pasta"
```

O pacote contém configurações iniciais e os shaders integrados compilados pelo build. Caches, registros, arquivos pessoais, executáveis do jogo e extensões opcionais ficam de fora.
