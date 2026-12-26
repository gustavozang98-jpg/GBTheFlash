//! Ajuda contextual de imagem e reconstrução.
pub(super) fn detail(key: &str) -> Option<&'static str> {
    Some(match key {
        "resolution" => {
            "Define os pixels da saída. Resoluções maiores exigem mais trabalho da GPU e mais memória para os buffers. Reinicie para aplicar."
        }
        "display_mode" => {
            "Sem bordas ocupa o monitor. Janela permite mover a imagem. A composição e a apresentação podem variar com o Windows. Alt+Enter alterna."
        }
        "hdr" => {
            "HDR10 exige monitor compatível e HDR ligado no Windows. Abra Configurações > Sistema > Tela > HDR, ative Usar HDR e reinicie o jogo."
        }
        "frame_rate" => {
            "Limita a taxa desejada. Um limite menor pode estabilizar o ritmo quando há folga. Aumentar o limite não acelera a renderização."
        }
        "exposure" => {
            "Ajusta o brilho antes da interface. Valores altos clareiam a cena e podem apagar detalhes claros. Muda ao vivo."
        }
        "ps5_pro_profile" => {
            "Na próxima abertura, sugere RR, Reflex e texturas para opções em Padrão. Escolhas manuais, resolução e modo nativo são preservados. RR pode aumentar o custo da GPU."
        }
        "texture_detail" => {
            "Padrão mantém os níveis pedidos pelo jogo. Reduzir usa níveis menos detalhados e pode aliviar a memória. Observe superfícies próximas."
        }
        "vehicle_max_texture_quality" => {
            "Solicita a qualidade máxima das texturas de veículos. O efeito visual e o ganho de desempenho precisam ser verificados na mesma cena."
        }
        "depth_of_field" => {
            "Ligado permite desfoque conforme a distância. Desligado deixa a cena mais nítida. Experimental. Reinicie para aplicar."
        }
        "first_person" => {
            "Alterna a câmera a pé e ao dirigir. A posição dos braços depende da câmera e do FOV."
        }
        "vignette" => {
            "Ligado escurece as bordas da imagem. Desligado remove o efeito. Experimental. Reinicie para aplicar."
        }
        "aim_vignette" => {
            "Ligado escurece as bordas ao mirar ou acelerar. Desligado reduz esse efeito. Experimental. Reinicie para aplicar."
        }
        "dark_edges" => {
            "Controla o escurecimento das bordas. Desligado pode revelar blocos em alguns efeitos. Experimental. Reinicie para aplicar."
        }
        "heat_haze" => {
            "Ligado permite distorção por calor. Desligado remove esse efeito. Experimental. Reinicie para aplicar."
        }
        "draw_scale" => {
            "Aumentar mantém objetos distantes visíveis. Reduzir pode diminuir chamadas de desenho e trabalho de CPU e GPU. Observe a distância das mudanças de detalhe."
        }
        "crowd_density" => {
            "Controla a densidade de pedestres. Reduzir pode diminuir simulação e desenho. A quantidade real depende da cena."
        }
        "traffic_density" => {
            "Controla a densidade de veículos. Reduzir pode diminuir simulação e desenho. Compare na mesma rua e horário."
        }
        "parked_vehicle_density" => {
            "Seguir trânsito acompanha o controle de trânsito. Um percentual próprio limita os veículos estacionados em novas criações. Veículos existentes permanecem no mundo."
        }
        "interior_scenario_ped_density" => {
            "Controla os NPCs de cenários internos que usam a densidade nativa. 100% mantém o comportamento normal. NPCs de missão podem usar outro sistema. A ponte nativa PortGB precisa estar disponível."
        }
        "scaling_mode" => {
            "Escala interna do jogo. Com um reconstrutor ativo, a escala dele prevalece. Resoluções internas menores reduzem o trabalho de GPU."
        }
        "taa" => {
            "Zero desliga o filtro temporal. Valores positivos combinam informações de quadros anteriores. Pode reduzir serrilhado e deixar rastros em movimento."
        }
        "motion_blur" => {
            "Controla o desfoque de movimento. Zero desliga a intensidade. Valores maiores suavizam o movimento e podem esconder detalhes."
        }
        "motion_blur_limit" => {
            "Limita o comprimento do desfoque. Valores menores deixam objetos em movimento mais definidos. Depende da intensidade do desfoque."
        }
        "motion_blur_scale" => {
            "Multiplica o desfoque de movimento. Reduzir preserva detalhes durante a rotação da câmera. Depende do efeito de desfoque."
        }
        "gamma" => {
            "Ajusta a luminosidade dos tons médios. Valores diferentes podem esconder detalhes nas sombras ou nas áreas claras. O padrão do jogo é 15."
        }
        "sync_interval" => {
            "Define quantas atualizações da tela duram um quadro. Intervalos maiores reduzem a frequência de apresentação e podem aumentar a latência."
        }
        "idle_heap_trim" => {
            "Experimental. Libera heaps vazios após o período de espera sob pressão de memória. Pode exigir novas alocações depois. Reinicie para aplicar."
        }
        "rain_fix" => {
            "Ligado por padrão. Corrige a renderização da chuva quando o clima usa chuva. Desligado restaura o comportamento original."
        }
        "panel_scale" => {
            "Muda o tamanho do texto e dos painéis. Escalas maiores facilitam a leitura e ocupam mais espaço da tela."
        }
        "upscaler" => {
            "DLSS reconstrói a imagem a partir de uma resolução interna menor. Desligado, o jogo usa seu caminho padrão. Para testar qualidade máxima, escolha DLSS e modo Native."
        }
        "upscaler_mode" => {
            "Nativo usa a resolução de saída. Escolha um modo ou uma escala de 25% a 100% em passos de 5%. A escala específica do método prevalece quando definida."
        }
        "dlss_scale" => {
            "Escala interna exclusiva do DLSS, de 25% a 100% em passos de 5%. Padrão usa o modo geral. A mudança reinicia o recurso de reconstrução."
        }
        "fsr_scale" => {
            "Escala interna exclusiva do FSR, de 25% a 100% em passos de 5%. Padrão usa o modo geral. A mudança reinicia o recurso de reconstrução."
        }
        "xess_scale" => {
            "Escala interna exclusiva do XeSS, de 25% a 100% em passos de 5%. Padrão usa o modo geral. A mudança reinicia o recurso de reconstrução."
        }
        "fsr_sharpening" => {
            "Ajusta a nitidez do RCAS integrado ao FSR de 0 a 1. Zero desliga o filtro. Padrão acompanha a força antiga do DLSS. Muda ao vivo."
        }
        "xess_sharpener" => {
            "Escolhe RCAS ou CAS para o filtro adicional do XeSS. Padrão acompanha o filtro DLSS. A intensidade é independente. Muda ao vivo."
        }
        "xess_preset" => {
            "Escolhe o perfil do XeSS. Automático acompanha a escala. Se o perfil não comportar a escala, usa o automático. Reinicie para aplicar."
        }
        "rr_preset" => {
            "Sugere o modelo da reconstrução de raios ao driver NVIDIA. O suporte varia por versão do runtime. Reinicie ao mudar. Requer RR e DLSS."
        }
        "upscaler_sharpening" => {
            "Zero desliga a nitidez extra. Valores maiores realçam bordas e podem criar halos. Muda ao vivo. Se houver contornos brilhantes, experimente reduzir para zero."
        }
        "dlss_preset" => {
            "Orienta o modelo de super-resolução ou DLAA. O driver pode substituir a escolha. Reinicie após mudar. Para começar, mantenha o padrão e compare rastros em movimento."
        }
        "upscaler_sharpener" => {
            "RCAS e CAS aplicam filtros de nitidez ao DLSS. XeSS tem filtro próprio e FSR usa RCAS integrado. A intensidade zero desliga a nitidez. Muda ao vivo."
        }
        "ray_reconstruction" => {
            "Requer DLSS e guias de raios válidas. Com XeSS ou FSR fica indisponível. O estado mostra o motivo quando aguarda. Muda ao vivo quando suportado."
        }
        "neural_rendering" => {
            "Liga o realce neural interno quando o runtime oferece suporte. Desligado preserva a saída sem esse passe. O efeito pode aumentar o tempo de GPU. Muda ao vivo."
        }
        "neural_priority" => {
            "Ligado, tenta manter o neural interno ativo sob pressão de VRAM. O driver ainda pode atrasar ou recusar uma alocação. Reinicie para aplicar."
        }
        "neural_rendering_backend" => {
            "Auto escolhe uma rota compatível. openNR usa a compatibilidade local. NGX depende do suporte NVIDIA. Reinicie ao mudar. Confira o estado neural no painel."
        }
        "neural_rendering_model" => {
            "A solicita Legacy; B solicita Small FP8. São alternativas de rede, independentes do estilo. Reinicie ao mudar. O runtime pode usar outra rede se necessário."
        }
        "neural_rendering_scale" => {
            "100% usa a saída. Menos reduz custo e detalhes. Acima de 100% usa superamostragem experimental e mais VRAM, se o driver permitir. Muda ao vivo."
        }
        "frame_generation" => {
            "2x a 6x solicitam quadros extras conforme o gerador. MVFG interpola no port. DLSS e XeSS dependem do runtime e da GPU. XeSS exige reiniciar ao mudar."
        }
        "frame_generator" => {
            "Escolhe DLSS, FSR, XeSS ou MVFG. XeSS cria a cadeia de apresentação ao iniciar. Reinicie após entrar ou sair de XeSS."
        }
        "reflex" => {
            "Ligado reduz a latência em GPUs NVIDIA compatíveis. Boost mantém clocks elevados e pode aumentar consumo. Desligado remove o controle. Comece com ligado."
        }
        "frame_warp" => {
            "Experimental. Ajusta a visão 3D ao movimento da mira. Desligado mantém a visão normal. Requer RTX, runtime e upscaling. Pode funcionar com DLSS FG."
        }
        "frame_warp_reach" => {
            "Limita a correção da mira em graus. Valores maiores podem borrar as bordas. Requer Frame Warp ligado. Compare valores baixos durante movimentos rápidos."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::detail;

    #[test]
    fn neural_controls_explain_restart_and_independent_routes() {
        assert!(detail("neural_rendering").unwrap().contains("interno"));
        let priority = detail("neural_priority").unwrap();
        assert!(priority.contains("tenta") && priority.contains("Reinicie"));
    }
}
