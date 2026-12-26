//! Portuguese presentation for runtime diagnostics shown in F10. Keep driver
//! errors and library names intact so they can be found in the game log.

pub(super) fn localize(mut status: String) -> String {
    if let Some(filter) = status
        .strip_prefix("Off (DLSS filter: ")
        .and_then(|s| s.strip_suffix(")."))
    {
        return format!("Desligado. Filtro DLSS selecionado: {filter}.");
    }
    if let Some(rest) = status.strip_prefix("DLSS error ") {
        return format!("Erro do DLSS: {rest}");
    }
    if let Some(rest) = status.strip_prefix("Intel XeSS ") {
        let rest = rest
            .replace(
                " frame generation is on (chosen at startup)",
                " Frame Generation ligado ao iniciar",
            )
            .replace(
                " generates (chosen at startup)",
                " gera quadros, escolhido ao iniciar",
            )
            .replace(
                "waiting for the upscaler's frames",
                "aguardando quadros do reconstrutor",
            )
            .replace(
                "these entries count in a run without it",
                "estes valores se referem a uma execução sem ele",
            )
            .replace(
                " requested; Intel caps XeSS FG at ",
                " solicitados. A Intel limita XeSS FG a ",
            )
            .replace(
                " on non-Intel GPUs — 3x/4x require Intel Arc",
                " em GPUs de outras marcas. 3x/4x exigem Intel Arc",
            );
        return format!("Intel XeSS {rest}");
    }
    // These messages can be joined by the runtime. Translate each known part.
    for (from, to) in [
        (
            "Rain Fix unavailable. Requires the weather hook for build 1.0.2.1.",
            "Correção de chuva indisponível. Exige o hook de clima da versão 1.0.2.1.",
        ),
        (
            "Unavailable (NGX SuperSamplingDenoising missing; check bin/dlss/nvngx_dlssd.dll).",
            "Indisponível. NGX SuperSamplingDenoising ausente. Confira bin/dlss/nvngx_dlssd.dll.",
        ),
        (
            "Fell back to DLSS SR after driver refusals.",
            "O driver recusou RR. Foi usado DLSS Super Resolution.",
        ),
        (
            "Off (DLSS Super Resolution active).",
            "Desligado. DLSS Super Resolution ativo.",
        ),
        (
            "On (waiting for G-buffer pass).",
            "Ligado. Aguardando a passagem do G-buffer.",
        ),
        ("Active (", "Ativo ("),
        (" upscalings", " quadros reconstruídos"),
        (" SR fallbacks", " retornos para DLSS SR"),
        (
            "Waits for the title's frame reset.",
            "Aguardando a reinicialização de quadros do jogo.",
        ),
        (
            "Taken at the next start.",
            "Aplica na próxima inicialização.",
        ),
        (
            "Series S native mode unavailable. Using Quality.",
            "Modo nativo indisponível no Series S. Usando Qualidade.",
        ),
        (" answers.", " ativo."),
        (" not there: ", " indisponível. Motivo técnico. "),
        ("Not there: ", "Indisponível. Motivo técnico. "),
        (
            "Paused while XeSS frame generation uses Intel XeLL.",
            "Pausado enquanto o XeSS Frame Generation usa Intel XeLL.",
        ),
        (
            "Given to the driver at the title's next frame.",
            "O driver recebe a opção no próximo quadro do jogo.",
        ),
        ("The driver refused the mode.", "O driver recusou o modo."),
        (
            "Requested, but Windows HDR is off on this display (running SDR).",
            "Solicitado. O HDR do Windows está desligado nesta tela. A imagem usa SDR.",
        ),
        (
            "Active: HDR10 (paper white ",
            "HDR10 ativo. Branco de referência em ",
        ),
        (" nits).", " nits."),
        (
            "now: borderless fullscreen",
            "Agora. Tela cheia sem bordas.",
        ),
        ("now: windowed", "Agora. Janela."),
        (
            "not in effect: the title's band choice is not the layer's on this build",
            "Sem efeito. A seleção de faixas do jogo não corresponde à camada nesta versão.",
        ),
        (
            "Crowd density hooks are unavailable for this build.",
            "Controle de multidão indisponível nesta versão.",
        ),
        (
            "Traffic density hooks are unavailable for this build.",
            "Controle de trânsito indisponível nesta versão.",
        ),
        (
            "XeSS frame generation is unavailable. Enable it at startup with libxess_fg.dll and libxell.dll installed.",
            "XeSS Frame Generation indisponível. Exige libxess_fg.dll e libxell.dll e deve ser ativado ao iniciar.",
        ),
        (
            "Needs the layer's upscaler (DLSS or FSR) on.",
            "Ative o reconstrutor da camada (DLSS ou FSR).",
        ),
        (
            "DLSS: taken at the title's next present.",
            "DLSS. Aplica na próxima apresentação do jogo.",
        ),
        (
            " configured, waiting for samples.",
            " configurado. Aguardando amostras.",
        ),
        (
            " configured, recent average ",
            " configurado. Média recente de ",
        ),
        ("x requested, cap ", "x solicitado, limite de "),
        (" Its most is ", " Máximo de "),
        (
            "taken at the title's next present.",
            "aplica na próxima apresentação do jogo.",
        ),
        (" generates ", " gera "),
        (" to each frame", " por quadro original"),
        (" by ", " usando "),
        (" failed: ", " falhou. Motivo técnico. "),
        (" on DLSS's picture", " na imagem do DLSS"),
        ("linear HDR", "HDR linear"),
        (
            "FSR's own sharpening (RCAS).",
            "Nitidez do próprio FSR (RCAS).",
        ),
        (
            "The title's own upscaler is not sharpened.",
            "O reconstrutor do jogo não recebe este filtro de nitidez.",
        ),
        (
            "nvngx_latewarp.dll not found (place in dlss/)",
            "nvngx_latewarp.dll ausente. Coloque em dlss/.",
        ),
        (
            "NVIDIA Reflex 2 unavailable: NGX feature 15 failed (see log)",
            "NVIDIA Reflex 2 indisponível. A função NGX 15 falhou. Consulte o log.",
        ),
        (
            "Paused: frame generation is on and GBTHEFLASH_FRAME_WARP_WITH_FG=0",
            "Pausado. Frame Generation ligado e GBTHEFLASH_FRAME_WARP_WITH_FG=0.",
        ),
        (
            "Paused: FSR/XeSS frame generation (use DLSS or turn it off)",
            "Pausado pelo FSR/XeSS Frame Generation. Use DLSS ou desligue a geração de quadros.",
        ),
        (
            "Paused: DLSS-G refused the distortion field (until resize)",
            "Pausado. DLSS-G recusou o campo de distorção até a próxima mudança de tamanho.",
        ),
        (
            "Paused: picture stretched to the window",
            "Pausado. A imagem está esticada até a janela.",
        ),
        (
            "NVIDIA Reflex 2 (calibrating mouse...)",
            "NVIDIA Reflex 2 calibrando o mouse...",
        ),
        (
            "NVIDIA Reflex 2 ready (warps while the camera turns)",
            "NVIDIA Reflex 2 pronto. Ajusta a imagem durante a rotação da câmera.",
        ),
        ("input age ", "idade da entrada "),
        (" deg", " graus"),
    ] {
        if from != to {
            status = status.replace(from, to);
        }
    }
    status
}

#[cfg(test)]
mod tests {
    use super::localize;

    #[test]
    fn translates_common_status_and_keeps_driver_details() {
        assert_eq!(localize("DLSS answers.".into()), "DLSS ativo.");
        assert_eq!(
            localize("Active (12 upscalings, 2 SR fallbacks).".into()),
            "Ativo (12 quadros reconstruídos, 2 retornos para DLSS SR)."
        );
        assert_eq!(
            localize("Not there: 0x887A0005.".into()),
            "Indisponível. Motivo técnico. 0x887A0005."
        );
        assert_eq!(
            localize("Active: HDR10 (paper white 150 nits).".into()),
            "HDR10 ativo. Branco de referência em 150 nits."
        );
        assert_eq!(localize(String::new()), "");
    }
}
