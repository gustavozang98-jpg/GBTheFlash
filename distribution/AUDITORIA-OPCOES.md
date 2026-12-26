# Auditoria das configurações

Na raiz do projeto, execute `python distribution\auditar_opcoes.py` no Windows com Python e Rust instalados. O teste usa arquivos temporários e preserva a instalação e os saves.

| Catálogo | Opções | Valores testados | Resultado |
| --- | ---: | ---: | --- |
| F10 | 93 | 1.409 | Aprovado |
| Inicialização | 23 | 71 | Aprovado |

O teste exercita a gravação e a releitura em memória pelas funções do launcher, verifica a preservação das demais chaves e testa a interpretação dos valores do F10 pelo código do jogo. A coleta local de uma amostra de desempenho do processo de teste também passou.

O teste cobre a configuração. A interação com a interface, a aplicação das mudanças durante a partida, o enquadramento ultrawide e o desempenho da geração de quadros precisam de validação em execução.
