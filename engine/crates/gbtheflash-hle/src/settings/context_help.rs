//! Explanations of the selected setting and its effects in the F10 panel.
pub(super) fn description(key: &str) -> Option<&'static str> {
    Some(match key {
        "upscaler" => {
            "Off mantém o caminho do jogo. DLSS usa NGX, FSR usa FidelityFX e XeSS usa Intel. A escala de cada método é independente."
        }
        "upscaler_mode" => {
            "Nativo usa a saída. Escolha um perfil ou escala de 25% a 100%, de 1 em 1%. A escala específica do método tem prioridade."
        }
        "dlss_scale" | "fsr_scale" | "xess_scale" => {
            "Define os pixels internos deste método, de 25% a 100%, de 1 em 1%. Padrão usa o modo geral. A troca recria recursos na sessão."
        }
        "ray_reconstruction" => {
            "Ligado solicita RR com guias de raios válidos. Com XeSS e FSR, o RR tenta reconstruir na resolução interna antes da ampliação. Requer RTX e NGX compatível."
        }
        "rr_preset" => {
            "Solicita o modelo de reconstrução de raios ao driver. O suporte varia por runtime. A troca recria o recurso. Pode ser usado com DLSS, XeSS e FSR."
        }
        "dlss_preset" => {
            "Orienta o modelo de super-resolução ou DLAA. O driver pode substituir a escolha. A troca recria o recurso. Compare detalhes e rastros em movimento."
        }
        "xess_preset" => {
            "Escolhe o perfil XeSS. Automático acompanha a escala. Se o perfil não comportar a escala, usa o automático. A troca recria o contexto."
        }
        "neural_priority" => {
            "Ligado tenta manter o neural sob pressão de VRAM. Desligado permite pausas de memória. O driver pode recusar alocações. Muda ao vivo."
        }
        "idle_heap_trim" => {
            "Ligado libera heaps vazios sob pressão após a espera. Desligado mantém a política normal. Liberar pode exigir novas alocações. Muda ao vivo."
        }
        _ => return None,
    })
}

pub(super) fn impact(key: &str) -> &'static str {
    match key {
        "resolution" => "Mais pixels elevam o custo de GPU e o tamanho dos buffers.",
        "display_mode" => {
            "Janela e sem bordas alteram a apresentação. Recriar a janela pode interromper a imagem."
        }
        "hdr" => {
            "Ligado solicita HDR10. Desligado usa SDR. Depende do monitor e do HDR do Windows."
        }
        "hdr_paper_white" => {
            "Mais nits clareiam o branco de referência. A resolução permanece igual."
        }
        "hdr_peak_nits" => "Define o teto de brilho HDR. Um valor alto pode alterar os realces.",
        "frame_rate" => {
            "120 e ilimitado elevam o teto solicitado. Um limite menor pode reduzir consumo quando há folga."
        }
        "upscaler" => {
            "DLSS usa NGX; XeSS usa Intel; FSR usa FidelityFX. Off mantém o caminho do jogo. A troca pode recriar buffers."
        }
        "upscaler_mode" | "dlss_scale" | "fsr_scale" | "xess_scale" => {
            "Escala menor reduz pixels e custo de GPU. Escala maior preserva detalhes e usa mais memória."
        }
        "upscaler_sharpening" | "xess_sharpening" | "fsr_sharpening" => {
            "Zero desliga a nitidez extra. Valores altos realçam detalhes e podem criar halos. O filtro usa GPU."
        }
        "upscaler_sharpener" | "xess_sharpener" => {
            "RCAS e CAS usam filtros diferentes. A força zero evita o passe extra quando possível."
        }
        "dlss_preset" | "rr_preset" | "xess_preset" => {
            "O perfil altera a rede ou o algoritmo solicitado. Pode mudar nitidez, estabilidade e custo. Automático segue a escala."
        }
        "xess_exposure" => {
            "1 mantém a exposição do jogo. Outros valores alteram o brilho usado na reconstrução."
        }
        "xess_velocity" => {
            "1 mantém os vetores do jogo. Valores diferentes podem aumentar rastros ou cintilação."
        }
        "xess_jitter" => {
            "1 mantém a amostragem do jogo. Outros valores podem causar tremulação e perda de detalhes."
        }
        "ray_reconstruction" => {
            "Desligado mantém o caminho normal. Ligado adiciona trabalho e memória para guias e reconstrução. O estado informa a avaliação real."
        }
        "neural_rendering" => {
            "Ligado processa a imagem final com a rede e pode consumir bastante GPU e VRAM. Desligado pula esse passe."
        }
        "neural_rendering_backend" => {
            "Auto escolhe um runtime disponível. NGX e openNR têm requisitos próprios. A troca precisa reiniciar."
        }
        "neural_rendering_model" => {
            "A e B solicitam redes diferentes. O runtime pode usar um modelo alternativo. A troca recria a rede."
        }
        "neural_rendering_scale" => {
            "100% usa a saída. Acima disso, a imagem é interpolada e filtrada após o passe neural. Usa mais VRAM e depende do driver."
        }
        "neural_style" => {
            "A, B e C solicitam estilos da rede. O resultado depende do runtime. Compare cores e detalhes na mesma cena."
        }
        "neural_intensity" => {
            "Zero remove o efeito. De 0 a 1 controla a mistura do runtime. Acima de 1 amplifica a diferença na composição local."
        }
        "neural_structure" => {
            "Ajusta a estrutura neural de 0 a 4. Acima de 2, a proteção de luminância aumenta gradualmente para reduzir cintilação."
        }
        "neural_tone" => {
            "O port usa zero por padrão. Um é o padrão do runtime. Valores negativos e acima de um alteram a entrada da rede."
        }
        "neural_skin" => {
            "Menos 1 acompanha a estrutura geral. Outros valores controlam a pele com a máscara automática ligada."
        }
        "neural_auto_mask" => {
            "Ligado separa pele e estrutura. Desligado usa a estrutura geral e ignora o valor específico de pele."
        }
        "frame_generation" => {
            "Off usa quadros renderizados. 2x ou mais solicita quadros extras conforme suporte. Pode aumentar VRAM, latência e rastros."
        }
        "frame_generator" => {
            "Escolhe DLSS, FSR, XeSS ou MVFG. Entrar ou sair de XeSS exige recriar a apresentação. MVFG usa o gerador do port."
        }
        "frame_camera" => {
            "Real usa a câmera do jogo. Projeção usa pose neutra. Synced tenta capturar a câmera do resolve e usa projeção e vetores sem captura válida. Muda ao vivo."
        }
        "mfg_unlocker" => {
            "Auto segue o launcher. On solicita o interposer externo configurado para MFG. Off impede o carregamento. Reinicie para aplicar."
        }
        "dualsense_haptics" => {
            "Auto usa os sinais hápticos ao detectar DualSense. On solicita o player mesmo sem controle conectado. Off mantém a vibração convencional. Reinicie para aplicar."
        }
        "dualsense_speaker" => {
            "Auto e On permitem áudio do jogo no alto-falante do DualSense USB. Com fones conectados o controle usa o conector. Off mantém o áudio no dispositivo principal. Reinicie para aplicar."
        }
        "dualsense_radio" => {
            "Auto e On permitem rotear o rádio ao controle quando o alto-falante está ativo. Off mantém o rádio na saída principal. Reinicie para aplicar."
        }
        "dualsense_haptics_gain" => {
            "Cada 1 dB altera a amplitude dos atuadores. Valores positivos aumentam a intensidade e podem saturar. Negativos reduzem. Muda ao vivo."
        }
        "dualsense_speaker_gain" => {
            "Cada 1 dB altera a amplitude do áudio no controle USB. Valores positivos podem saturar. Negativos reduzem. Muda ao vivo."
        }
        "reflex" => {
            "Ligado reduz filas quando suportado. Boost pode manter clocks altos e consumir mais energia. Off desliga o controle."
        }
        "frame_warp" => {
            "Ligado solicita correção de visão pela mira. Requer runtime compatível e pode usar GPU extra. Off mantém a visão normal."
        }
        "frame_warp_reach" => {
            "Valores maiores permitem correções maiores e podem deformar bordas. Requer Frame Warp ligado."
        }
        "ps5_pro_profile" => {
            "Ligado sugere ajustes na próxima abertura. Escolhas manuais são preservadas. RR pode elevar o custo da GPU."
        }
        "texture_detail" => {
            "Detalhe maior pode ocupar mais VRAM. Reduzir pode suavizar texturas próximas."
        }
        "draw_scale" => {
            "Mais distância pode aumentar trabalho de CPU, GPU e memória. Reduzir muda a visibilidade ao longe."
        }
        "crowd_density"
        | "traffic_density"
        | "parked_vehicle_density"
        | "interior_scenario_ped_density" => {
            "Mais entidades podem aumentar simulação e desenho. Reduzir pode aliviar CPU e GPU."
        }
        "exposure" | "gamma" => {
            "Valores maiores alteram a luminosidade. Ajustes extremos podem esconder detalhes claros ou escuros."
        }
        "depth_of_field" | "vignette" | "aim_vignette" | "dark_edges" | "heat_haze" => {
            "Ligado permite o efeito descrito. Desligado solicita sua remoção. O custo depende da cena."
        }
        "first_person" | "fov" => {
            "O campo de visão muda a área visível. Valores maiores podem mostrar mais objetos e alterar a perspectiva."
        }
        "scaling_mode" | "taa" => {
            "A escala e o filtro temporal afetam detalhes e estabilidade. O reconstrutor selecionado pode assumir esse trabalho."
        }
        "motion_blur" | "motion_blur_limit" | "motion_blur_scale" => {
            "Valores maiores ampliam o desfoque. Zero na intensidade reduz o efeito. O resultado depende do movimento."
        }
        "sync_interval" => {
            "Intervalos maiores reduzem a frequência de apresentação e podem elevar a latência."
        }
        "idle_heap_trim" => {
            "Liberar heaps pode aliviar VRAM e causar novas alocações depois. Desligado usa a política normal."
        }
        "rain_fix" => {
            "Ligado solicita a correção visual da chuva. Desligado retira a correção. O efeito depende da cena."
        }
        "panel_scale" => {
            "Valores maiores ampliam o texto e os painéis. A mudança afeta a interface."
        }
        _ => "",
    }
}

pub(super) fn choice(key: &str, value: Option<f64>) -> &'static str {
    let Some(value) = value else {
        return "Padrão usa a política inicial desta opção.";
    };
    match key {
        "upscaler" => match value as u32 {
            0 => "O reconstrutor externo fica desligado.",
            1 => "DLSS reconstrói a imagem com o runtime NVIDIA.",
            2 => "FSR reconstrói a imagem com FidelityFX.",
            _ => "XeSS reconstrói a imagem com o runtime Intel.",
        },
        "reflex" if value == 1.0 => "Reflex ligado controla a fila de baixa latência.",
        "reflex" if value == 2.0 => {
            "Boost solicita clocks elevados junto ao Reflex e pode aumentar o consumo."
        }
        "frame_generator" if value == 1.0 => {
            "DLSS solicita geração de quadros pelo runtime NVIDIA."
        }
        "frame_generator" if value == 2.0 => "FSR solicita geração de quadros por FidelityFX.",
        "frame_generator" if value == 4.0 => {
            "MVFG solicita a interpolação de múltiplos quadros pelo port."
        }
        "frame_camera" if value == 2.0 => {
            "Synced usa a câmera capturada quando o resolve é reconhecido. Sem captura válida usa projeção e vetores. A captura pode faltar em menus e veículos."
        }
        "frame_camera" if value == 1.0 => {
            "Projeção ignora a pose da câmera na interpolação. Compare rastros durante movimentos."
        }
        "frame_camera" => "Real usa a posição e a orientação fornecidas pelo jogo.",
        "frame_generator" => "XeSS solicita a cadeia de apresentação Intel.",
        "neural_rendering_backend" if value == 0.0 => {
            "Auto escolhe uma rota neural compatível na inicialização."
        }
        "neural_rendering_backend" if value == 1.0 => {
            "NGX usa o runtime NVIDIA assinado quando disponível."
        }
        "neural_rendering_backend" => {
            "openNR solicita a rota de compatibilidade local para GPUs elegíveis."
        }
        "neural_rendering_model" if value == 0.0 => {
            "Padrão deixa a escolha da rede para o runtime."
        }
        "neural_rendering_model" if value == 1.0 => "Legacy solicita a primeira rede disponível.",
        "neural_rendering_model" => "Small FP8 solicita a segunda rede quando disponível.",
        "neural_style" if value == 0.0 => {
            "Style A solicita o estilo sem a gradação adicional dos outros estilos."
        }
        "neural_style" if value == 1.0 => {
            "Style B solicita uma gradação com menos contraste e saturação."
        }
        "neural_style" => "Style C solicita uma gradação com saturação reduzida.",
        "neural_intensity" if value > 3.0 => {
            "Experimental. Amplifica a composição local e pode criar halos, ruído e perda de naturalidade."
        }
        "neural_intensity" if value > 1.0 => {
            "A composição local amplifica a diferença acima da intensidade máxima do runtime."
        }
        "neural_skin" if value < 0.0 => "A pele acompanha o valor da estrutura geral.",
        "neural_skin" => {
            "Selecionar este valor liga a máscara automática para separar pele e estrutura."
        }
        "neural_auto_mask" if value == 0.0 => {
            "A estrutura geral passa a controlar o detalhe da pele."
        }
        "neural_auto_mask" => "A rede recebe controles separados de pele e estrutura.",
        "dlss_preset" | "rr_preset" | "xess_preset" => {
            "O perfil selecionado é solicitado ao runtime. O modelo efetivo depende da versão instalada."
        }
        "upscaler_sharpener" | "xess_sharpener" if value == 0.0 => {
            "RCAS realça bordas e pode evidenciar ruído."
        }
        "upscaler_sharpener" | "xess_sharpener" => "CAS ajusta a nitidez com um filtro adaptativo.",
        "frame_rate" if value >= 1000.0 => {
            "Ilimitado solicita 1000 FPS ao jogo. Outros limites de apresentação podem prevalecer."
        }
        "frame_rate" => "O teto escolhido limita os quadros por segundo solicitados.",
        "neural_rendering" if value == 0.0 => "O passe neural fica desligado.",
        "neural_rendering" => "O passe neural é solicitado para a imagem final.",
        "ray_reconstruction" if value == 0.0 => {
            "O RR fica desligado e o método de ampliação continua."
        }
        "ray_reconstruction" => "O RR será tentado quando houver guias válidos.",
        "hdr" if value == 0.0 => "A saída solicita SDR.",
        "hdr" => "A saída solicita HDR10 quando o Windows e o monitor permitem.",
        "frame_generation" if value == 0.0 => "A geração de quadros fica desligada.",
        "frame_generation" => "A geração solicita quadros adicionais conforme o suporte.",
        "reflex" if value == 0.0 => "O controle Reflex fica desligado.",
        "frame_warp" if value == 0.0 => "A correção de visão fica desligada.",
        "neural_intensity" | "upscaler_sharpening" | "xess_sharpening" | "fsr_sharpening"
            if value == 0.0 =>
        {
            "A força selecionada é zero."
        }
        _ => "",
    }
}
