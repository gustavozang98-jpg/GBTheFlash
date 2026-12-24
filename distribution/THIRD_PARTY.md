# Componentes de terceiros

O código do runtime é distribuído sob GPL-3.0-or-later conforme engine/LICENSE. A interface também inclui sua licença em launcher/LICENSE. Avisos específicos estão nos diretórios dos componentes.

O pacote binário local usa bibliotecas de execução de terceiros fornecidas na entrada do empacotador. Elas mantêm seus respectivos termos. Entre elas estão Microsoft Direct3D 12 Agility SDK, NVIDIA DLSS/Streamline, AMD FidelityFX, Intel XeSS, SDL e Python.

Antes de compartilhar o pacote binário, confirme os termos de redistribuição das versões exatas das bibliotecas com seus fornecedores e inclua os avisos exigidos. A licença do código do projeto não concede direitos sobre essas bibliotecas ou sobre os arquivos do jogo. Nenhum arquivo do GTA é incluído.

Os avisos fornecidos com Streamline e Python são copiados junto com seus componentes quando presentes. O código fonte inclui os avisos existentes para D3D12 Memory Allocator e outros componentes vendorizados.

## Viscord

O candidato local inclui Viscord 0.2.0, copiado da instalação PortGB-Final do usuário para que a presença do Discord possa ser testada. O nome Nickolas de Luca Alberton aparece nos metadados do binário. Não havia código fonte nem texto de licença do Viscord nos arquivos locais; confirme as condições de redistribuição com o autor antes de publicar esse binário.

## Origem do código

GBTheFlash é uma distribuição derivada do código anteriormente baseado em VODKA, de skuza, que por sua vez deriva de larp. As contribuições e atribuições específicas permanecem nos comentários do código. As licenças originais são preservadas.

- https://github.com/skuza-oss/vodka
- https://github.com/jfm1894/larp
