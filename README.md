# GBTheFlash 1.0.5

Código-fonte para Windows x64.

- `engine/` contém o workspace Rust e os shaders integrados.
- `launcher/` contém a interface Tauri.
- `runtime-scripts/` contém a inicialização e o perfil de configuração.
- `distribution/` contém os scripts e o código do instalador.

`distribution/defaults/` guarda as configurações PortGB e a seleção de mods que são copiadas para uma instalação nova.
Instalações novas começam sem arquivos de jogada; o launcher permite criar um perfil vazio ou importar uma jogada existente.
O padrão atual ativa os mods que estão completos no pacote, incluindo Viscord para a presença do Discord.

Consulte `distribution/README.md` para construir os pacotes.
Os arquivos do jogo, dados pessoais, caches e extensões opcionais ficam fora da distribuição.
As licenças e os avisos de terceiros permanecem nos componentes correspondentes.

Consulte também [os avisos e a origem do código](distribution/THIRD_PARTY.md) e [a licença](LICENSE).
