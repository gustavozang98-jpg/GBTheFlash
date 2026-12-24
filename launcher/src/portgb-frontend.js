(function(){const a=document.createElement("link").relList;if(a&&a.supports&&a.supports("modulepreload"))return;for(const r of document.querySelectorAll('link[rel="modulepreload"]'))t(r);new MutationObserver(r=>{for(const l of r)if(l.type==="childList")for(const d of l.addedNodes)d.tagName==="LINK"&&d.rel==="modulepreload"&&t(d)}).observe(document,{childList:!0,subtree:!0});function o(r){const l={};return r.integrity&&(l.integrity=r.integrity),r.referrerPolicy&&(l.referrerPolicy=r.referrerPolicy),r.crossOrigin==="use-credentials"?l.credentials="include":r.crossOrigin==="anonymous"?l.credentials="omit":l.credentials="same-origin",l}function t(r){if(r.ep)return;r.ep=!0;const l=o(r);fetch(r.href,l)}})();async function i(e,a={},o){const invoke=window.__TAURI_INTERNALS__.invoke;if(e==="status"||e.startsWith("portgb_"))return invoke("portgb_api",{command:e,args:a});return invoke(e,a,o)}function j(e){if(e!==void 0){if(typeof e=="string")return e;if("ok"in e&&"cancel"in e)return{OkCancelCustom:[e.ok,e.cancel]};if("yes"in e&&"no"in e&&"cancel"in e)return{YesNoCancelCustom:[e.yes,e.no,e.cancel]};if("ok"in e)return{OkCustom:e.ok}}}async function z(e={}){return typeof e=="object"&&Object.freeze(e),await i("plugin:dialog|open",{options:e})}async function C(e,a){return await i("plugin:dialog|message",{message:e,title:a?.title,kind:a?.kind,buttons:j(a?.buttons)})}async function L(e,a){const o=typeof a=="string"?{title:a}:a,t=o?.okLabel||o?.cancelLabel,r=o?.okLabel??"Yes";return await C(e,{title:o?.title,kind:o?.kind,buttons:t?{ok:r,cancel:o.cancelLabel??"No"}:"YesNo"})===r}const B=[{"key":"resolution","label":"Resolu\u00e7\u00e3o do jogo","about":"Define a imagem produzida pelo jogo antes da apresenta\u00e7\u00e3o. Com reconstru\u00e7\u00e3o nativa, corresponde \u00e0 resolu\u00e7\u00e3o interna. Reinicie para aplicar.","choices":["default","3840x2400","3840x2160","3440x1440","2560x1600","2560x1440","1920x1200","1920x1080","1680x1050","1664x936","1280x800","1280x720"],"category":"Tela","when":"Start","defaultValue":"2560x1440"},{"key":"display_mode","label":"Modo de janela","about":"Sem bordas ocupa a tela. Janela permite mover a imagem. Alt+Enter alterna.","choices":["default","borderless","windowed"],"category":"Tela","when":"Now","defaultValue":"borderless"},{"key":"hdr","label":"HDR10","about":"Amplia brilho e cores em tela HDR com HDR ativado no Windows.","choices":["default","off","on"],"category":"Tela","when":"Start","defaultValue":"off"},{"key":"hdr_paper_white","label":"HDR \u2014 branco de refer\u00eancia","about":"Brilho de refer\u00eancia da interface em nits. Padr\u00e3o usa 150 nits. Muda ao vivo no HDR10.","choices":["default","40","60","80","100","120","150","200","250","300","400","500","600","800","1000"],"category":"Tela","when":"Now","defaultValue":"auto"},{"key":"hdr_peak_nits","label":"HDR \u2014 pico do monitor","about":"Pico em nits para o HDR10. Padr\u00e3o usa o monitor. Atualiza os metadados ao vivo.","choices":["default","100","200","400","600","800","1000","1200","1500","2000","4000","6000","10000"],"category":"Tela","when":"Now","defaultValue":"auto"},{"key":"frame_rate","label":"Limite de FPS","about":"Define a taxa de quadros desejada pelo jogo.","choices":["default","20","30","40","60","75","90","100","120","144","165","180","240","360","ilimitado"],"category":"Tela","when":"Now","defaultValue":"60"},{"key":"sync_interval","label":"Intervalo de sincroniza\u00e7\u00e3o","about":"Define quantas atualiza\u00e7\u00f5es de tela duram um quadro.","choices":["default","1","2","3","4"],"category":"Tela","when":"Reset","defaultValue":"jogo"},{"key":"panel_scale","label":"Tamanho do painel F9","about":"Ajusta o tamanho dos textos e do painel de desempenho.","choices":["default","75%","100%","125%","150%","200%"],"category":"Tela","when":"Now","defaultValue":"75%"},{"key":"exposure","label":"Exposi\u00e7\u00e3o","about":"Ajusta o brilho antes da composi\u00e7\u00e3o da interface.","choices":["default","-2.00","-1.75","-1.50","-1.25","-1.00","-0.75","-0.50","-0.25","0.00","+0.25","+0.50","+0.75","+1.00","+1.25","+1.50","+1.75","+2.00"],"category":"Imagem","when":"Now","defaultValue":"0.00"},{"key":"ps5_pro_profile","label":"PS5 Pro (inspirado)","about":"Aplica o perfil de qualidade de ilumina\u00e7\u00e3o, sombras, \u00e1gua, texturas e outros efeitos quando est\u00e3o em Padr\u00e3o. Preserva resolu\u00e7\u00e3o, reconstru\u00e7\u00e3o, gera\u00e7\u00e3o de quadros e escolhas manuais. Reinicie para aplicar.","choices":["default","off","on"],"category":"Imagem","when":"Start","defaultValue":"off"},{"key":"depth_of_field","label":"Profundidade de campo","about":"Experimental. Desligado remove o desfoque de profundidade.","choices":["default","off","on"],"category":"Imagem","when":"Start","defaultValue":"off"},{"key":"vignette","label":"Vinheta","about":"Experimental. Desligado remove o escurecimento dos cantos.","choices":["default","off","on"],"category":"Imagem","when":"Start","defaultValue":"on"},{"key":"aim_vignette","label":"Vinheta de mira e velocidade","about":"Experimental. Desligado remove o escurecimento ao mirar ou acelerar.","choices":["default","off","on"],"category":"Imagem","when":"Start","defaultValue":"on"},{"key":"dark_edges","label":"Bordas escuras","about":"Experimental. Desligado remove o escurecimento das bordas. Reative se surgirem blocos.","choices":["default","off","on"],"category":"Imagem","when":"Start","defaultValue":"off"},{"key":"heat_haze","label":"Distor\u00e7\u00e3o de calor","about":"Experimental. Desligado remove a distor\u00e7\u00e3o de calor. Preserva o c\u00e9u e a atmosfera.","choices":["default","off","on"],"category":"Imagem","when":"Start","defaultValue":"on"},{"key":"scaling_mode","label":"Escala de renderiza\u00e7\u00e3o do jogo","about":"Escala interna do jogo. Com DLSS ou FSR, vale a escala do reconstrutor.","choices":["default","1/1","1/2","2/3","3/4","4/5","5/6","7/8","9/10","11/12","14/15","29/30"],"category":"Imagem","when":"Reset","defaultValue":"jogo"},{"key":"taa","label":"Antisserrilhado temporal","about":"Zero desliga o filtro temporal. Valores positivos o ativam.","choices":["default","0","1","2"],"category":"Imagem","when":"Reset","defaultValue":"jogo"},{"key":"motion_blur","label":"Desfoque de movimento","about":"Ajusta o desfoque causado pelo movimento.","choices":["default","off","on"],"category":"Imagem","when":"Reset","defaultValue":"jogo"},{"key":"motion_blur_limit","label":"Limite do desfoque","about":"Define o comprimento m\u00e1ximo do desfoque de movimento.","choices":["default","4","8","12","16","24","32"],"category":"Imagem","when":"Now","defaultValue":"32"},{"key":"motion_blur_scale","label":"Escala do desfoque","about":"Multiplica a intensidade do desfoque de movimento.","choices":["default","0.25","0.5","0.75","1","1.5","2"],"category":"Imagem","when":"Now","defaultValue":"2"},{"key":"gamma","label":"Gamma","about":"Ajusta a gama da imagem. O valor padr\u00e3o do jogo \u00e9 15, equivalente a aproximadamente 2,4.","choices":["default","0","1","2","3","4","5","6","7","8","9","10","11","12","13","14","15","16","17","18","19","20","21","22","23","24","25","26","27","28","29","30"],"category":"Imagem","when":"Now","defaultValue":"30"},{"key":"dualsense_haptics","label":"\u00c1udio h\u00e1ptico DualSense","about":"Envia o \u00e1udio h\u00e1ptico do jogo aos atuadores via USB ou Bluetooth. Auto usa o controle PlayStation detectado. Reinicie para aplicar.","choices":["default","auto","on","off"],"category":"Imagem","when":"Start","defaultValue":"auto"},{"key":"dualsense_speaker","label":"Alto-falante DualSense","about":"Roteia o \u00e1udio destinado ao controle para o alto-falante USB. Com fones conectados mant\u00e9m a sa\u00edda do controle nos fones. Reinicie para aplicar.","choices":["default","auto","on","off"],"category":"Imagem","when":"Start","defaultValue":"auto"},{"key":"dualsense_radio","label":"R\u00e1dio da pol\u00edcia no DualSense","about":"Roteia a voz do r\u00e1dio ao alto-falante USB quando o \u00e1udio do controle est\u00e1 ativo. Off mant\u00e9m a voz na sa\u00edda principal. Reinicie para aplicar.","choices":["default","auto","on","off"],"category":"Imagem","when":"Start","defaultValue":"auto"},{"key":"dualsense_haptics_gain","label":"Ganho h\u00e1ptico DualSense","about":"Ajusta o volume dos sinais dos atuadores em decib\u00e9is. Valores positivos intensificam e negativos reduzem a vibra\u00e7\u00e3o. Muda ao vivo.","choices":["default","-24 dB","-23 dB","-22 dB","-21 dB","-20 dB","-19 dB","-18 dB","-17 dB","-16 dB","-15 dB","-14 dB","-13 dB","-12 dB","-11 dB","-10 dB","-9 dB","-8 dB","-7 dB","-6 dB","-5 dB","-4 dB","-3 dB","-2 dB","-1 dB","0 dB","1 dB","2 dB","3 dB","4 dB","5 dB","6 dB","7 dB","8 dB","9 dB","10 dB","11 dB","12 dB","13 dB","14 dB","15 dB","16 dB","17 dB","18 dB","19 dB","20 dB","21 dB","22 dB","23 dB","24 dB"],"category":"Imagem","when":"Now","defaultValue":"auto"},{"key":"dualsense_speaker_gain","label":"Ganho do alto-falante DualSense","about":"Ajusta o volume do \u00e1udio roteado ao controle em decib\u00e9is. Valores positivos amplificam e negativos reduzem. Muda ao vivo.","choices":["default","-24 dB","-23 dB","-22 dB","-21 dB","-20 dB","-19 dB","-18 dB","-17 dB","-16 dB","-15 dB","-14 dB","-13 dB","-12 dB","-11 dB","-10 dB","-9 dB","-8 dB","-7 dB","-6 dB","-5 dB","-4 dB","-3 dB","-2 dB","-1 dB","0 dB","1 dB","2 dB","3 dB","4 dB","5 dB","6 dB","7 dB","8 dB","9 dB","10 dB","11 dB","12 dB","13 dB","14 dB","15 dB","16 dB","17 dB","18 dB","19 dB","20 dB","21 dB","22 dB","23 dB","24 dB"],"category":"Imagem","when":"Now","defaultValue":"auto"},{"key":"dualsense_ps5_feel","label":"Sensa\u00e7\u00e3o PS5 no controle","about":"Auto instala os efeitos de vibra\u00e7\u00e3o e motor do PS5 ao detectar um controle PlayStation na inicializa\u00e7\u00e3o. On for\u00e7a os efeitos e off mant\u00e9m os originais. Reinicie para aplicar.","choices":["default","auto","on","off"],"category":"Imagem","when":"Start","defaultValue":"auto"},{"key":"vram_limit","label":"Limite de VRAM","about":"Define o teto do or\u00e7amento de mem\u00f3ria dedicada. Off usa o or\u00e7amento do Windows. O teto respeita o limite manual em MB quando menor.","choices":["default","off","50%","55%","60%","65%","70%","75%","80%","85%","90%","95%"],"category":"Imagem","when":"Now","defaultValue":"off"},{"key":"idle_heap_trim","label":"Limpeza r\u00e1pida de heaps","about":"Experimental. Devolve heaps vazios ap\u00f3s 2 s sob press\u00e3o de VRAM. Muda ao vivo. Pode aumentar recria\u00e7\u00f5es.","choices":["default","off","on"],"category":"Imagem","when":"Now","defaultValue":"off"},{"key":"rain_fix","label":"Corre\u00e7\u00e3o de chuva","about":"Restaura os presets de precipita\u00e7\u00e3o em clima chuvoso fora de miss\u00f5es. Desligar devolve o controle ao jogo.","choices":["default","off","on"],"category":"Imagem","when":"Now","defaultValue":"on"},{"key":"rain_density","label":"Densidade da chuva","about":"Escala a intensidade da chuva que cai pela corre\u00e7\u00e3o. 100% mant\u00e9m o efeito original. 0% reduz essa chuva a zero. Requer a corre\u00e7\u00e3o ligada.","choices":["default","0%","10%","20%","30%","40%","50%","60%","70%","80%","90%","100%"],"category":"Imagem","when":"Now","defaultValue":"70%"},{"key":"upscaler","label":"Reconstrutor de imagem","about":"Escolhe DLSS, FSR ou XeSS. Padr\u00e3o usa o reconstrutor do jogo.","choices":["default","off","dlss","fsr","xess"],"category":"Reconstru\u00e7\u00e3o","when":"Reset","defaultValue":"fsr"},{"key":"upscaler_mode","label":"Modo de reconstru\u00e7\u00e3o","about":"Define a escala interna por lado. As op\u00e7\u00f5es nomeadas usam perfis comuns. A sa\u00edda permanece independente.","choices":["default","native","ultra quality","quality","balanced","performance","ultra performance","XeSS 1.3x","XeSS 1.5x","XeSS 1.7x","XeSS 2.0x","XeSS 2.3x","25%","26%","27%","28%","29%","30%","31%","32%","33%","34%","35%","36%","37%","38%","39%","40%","41%","42%","43%","44%","45%","46%","47%","48%","49%","50%","51%","52%","53%","54%","55%","56%","57%","58%","59%","60%","61%","62%","63%","64%","65%","66%","67%","68%","69%","70%","71%","72%","73%","74%","75%","76%","77%","78%","79%","80%","81%","82%","83%","84%","85%","86%","87%","88%","89%","90%","91%","92%","93%","94%","95%","96%","97%","98%","99%","100%"],"category":"Reconstru\u00e7\u00e3o","when":"Reset","defaultValue":"native"},{"key":"dlss_scale","label":"Escala DLSS","about":"Escala interna por lado para este reconstrutor. Padr\u00e3o usa o modo comum. Muda no pr\u00f3ximo reset de renderiza\u00e7\u00e3o.","choices":["default","modo comum","25%","26%","27%","28%","29%","30%","31%","32%","33%","34%","35%","36%","37%","38%","39%","40%","41%","42%","43%","44%","45%","46%","47%","48%","49%","50%","51%","52%","53%","54%","55%","56%","57%","58%","59%","60%","61%","62%","63%","64%","65%","66%","67%","68%","69%","70%","71%","72%","73%","74%","75%","76%","77%","78%","79%","80%","81%","82%","83%","84%","85%","86%","87%","88%","89%","90%","91%","92%","93%","94%","95%","96%","97%","98%","99%","100%"],"category":"Reconstru\u00e7\u00e3o","when":"Reset","defaultValue":"modo comum"},{"key":"upscaler_sharpening","label":"Nitidez DLSS","about":"Ajusta a nitidez do DLSS. Zero evita o filtro adicional. XeSS tem controle pr\u00f3prio.","choices":["default","off","0.1","0.2","0.3","0.4","0.5","0.6","0.7","0.8","0.9","1"],"category":"Reconstru\u00e7\u00e3o","when":"Now","defaultValue":"1"},{"key":"dlss_preset","label":"Preset DLSS","about":"Sugest\u00e3o de modelo para super-resolu\u00e7\u00e3o DLSS. O driver pode substituir a escolha.","choices":["default","A","B","C","D","E","F","G","H","I","J","K","L","M","N","O"],"category":"Reconstru\u00e7\u00e3o","when":"Now","defaultValue":"E"},{"key":"upscaler_sharpener","label":"Filtro de nitidez","about":"Escolhe RCAS ou CAS para a nitidez do DLSS. XeSS pode herdar este filtro ou usar sua pr\u00f3pria escolha. CAS \u00e9 o padr\u00e3o. Muda ao vivo.","choices":["default","rcas","cas"],"category":"Reconstru\u00e7\u00e3o","when":"Now","defaultValue":"rcas"},{"key":"xess_scale","label":"Escala XeSS","about":"Escala interna por lado para este reconstrutor. Padr\u00e3o usa o modo comum. Muda no pr\u00f3ximo reset de renderiza\u00e7\u00e3o.","choices":["default","modo comum","25%","26%","27%","28%","29%","30%","31%","32%","33%","34%","35%","36%","37%","38%","39%","40%","41%","42%","43%","44%","45%","46%","47%","48%","49%","50%","51%","52%","53%","54%","55%","56%","57%","58%","59%","60%","61%","62%","63%","64%","65%","66%","67%","68%","69%","70%","71%","72%","73%","74%","75%","76%","77%","78%","79%","80%","81%","82%","83%","84%","85%","86%","87%","88%","89%","90%","91%","92%","93%","94%","95%","96%","97%","98%","99%","100%"],"category":"Reconstru\u00e7\u00e3o","when":"Reset","defaultValue":"modo comum"},{"key":"xess_sharpening","label":"Nitidez XeSS","about":"Valores negativos suavizam a imagem XeSS. Zero mant\u00e9m a sa\u00edda original. Positivos aumentam a nitidez. Muda ao vivo.","choices":["default","-0.25","-0.15","-0.05","off","0.1","0.2","0.3","0.4","0.5","0.6","0.7","0.8","0.9","1"],"category":"Reconstru\u00e7\u00e3o","when":"Now","defaultValue":"1"},{"key":"xess_sharpener","label":"Filtro XeSS","about":"Escolhe RCAS ou CAS para o filtro adicional do XeSS. Padr\u00e3o acompanha o filtro DLSS. A for\u00e7a \u00e9 ajustada em Nitidez XeSS.","choices":["default","rcas","cas"],"category":"Reconstru\u00e7\u00e3o","when":"Now","defaultValue":"DLSS filter"},{"key":"xess_preset","label":"Preset XeSS","about":"Escolhe o perfil XeSS. Autom\u00e1tico adapta \u00e0 escala. A troca recria os recursos no pr\u00f3ximo quadro. Perfis incompat\u00edveis usam o autom\u00e1tico.","choices":["default","autom\u00e1tico","native AA","ultra quality plus","ultra quality","quality","balanced","performance","ultra performance"],"category":"Reconstru\u00e7\u00e3o","when":"Reset","defaultValue":"autom\u00e1tico"},{"key":"xess_exposure","label":"Exposi\u00e7\u00e3o XeSS","about":"Multiplica a exposi\u00e7\u00e3o enviada ao XeSS. 1 mant\u00e9m a calibra\u00e7\u00e3o do jogo. Valores diferentes podem alterar brilho e estabilidade temporal.","choices":["default","0.5","0.75","1","1.25","1.5","1.75","2"],"category":"Reconstru\u00e7\u00e3o","when":"Now","defaultValue":"1"},{"key":"xess_velocity","label":"Escala de movimento XeSS","about":"Calibra\u00e7\u00e3o experimental dos vetores de movimento. 1 preserva os valores do jogo. Outros valores podem criar rastros. Muda ao vivo.","choices":["default","0.5","0.75","1","1.25","1.5","1.75","2"],"category":"Reconstru\u00e7\u00e3o","when":"Now","defaultValue":"1"},{"key":"xess_jitter","label":"Jitter XeSS","about":"Multiplica o deslocamento subpixel enviado ao XeSS. 1 mant\u00e9m o jogo. Outros valores podem causar cintila\u00e7\u00e3o. Experimental, muda ao vivo.","choices":["default","0.5","0.75","1","1.25","1.5","1.75","2"],"category":"Reconstru\u00e7\u00e3o","when":"Now","defaultValue":"1"},{"key":"fsr_scale","label":"Escala FSR","about":"Escala interna por lado para este reconstrutor. Padr\u00e3o usa o modo comum. Muda no pr\u00f3ximo reset de renderiza\u00e7\u00e3o.","choices":["default","modo comum","25%","26%","27%","28%","29%","30%","31%","32%","33%","34%","35%","36%","37%","38%","39%","40%","41%","42%","43%","44%","45%","46%","47%","48%","49%","50%","51%","52%","53%","54%","55%","56%","57%","58%","59%","60%","61%","62%","63%","64%","65%","66%","67%","68%","69%","70%","71%","72%","73%","74%","75%","76%","77%","78%","79%","80%","81%","82%","83%","84%","85%","86%","87%","88%","89%","90%","91%","92%","93%","94%","95%","96%","97%","98%","99%","100%"],"category":"Reconstru\u00e7\u00e3o","when":"Reset","defaultValue":"modo comum"},{"key":"fsr_sharpening","label":"Nitidez FSR","about":"Controla a nitidez RCAS do FSR de forma independente. Padr\u00e3o herda a for\u00e7a antiga do DLSS. Zero desliga a nitidez.","choices":["default","off","0.05","0.10","0.15","0.20","0.25","0.30","0.35","0.40","0.45","0.50","0.55","0.60","0.65","0.70","0.75","0.80","0.85","0.90","0.95","1"],"category":"Reconstru\u00e7\u00e3o","when":"Now","defaultValue":"1"},{"key":"taau_scale","label":"Escala TAAU","about":"Escala interna do reconstrutor do jogo. Jogo preserva a escala original. A sa\u00edda permanece independente.","choices":["default","25%","26%","27%","28%","29%","30%","31%","32%","33%","34%","35%","36%","37%","38%","39%","40%","41%","42%","43%","44%","45%","46%","47%","48%","49%","50%","51%","52%","53%","54%","55%","56%","57%","58%","59%","60%","61%","62%","63%","64%","65%","66%","67%","68%","69%","70%","71%","72%","73%","74%","75%","76%","77%","78%","79%","80%","81%","82%","83%","84%","85%","86%","87%","88%","89%","90%","91%","92%","93%","94%","95%","96%","97%","98%","99%","100%"],"category":"Reconstru\u00e7\u00e3o","when":"Reset","defaultValue":"100%"},{"key":"ray_reconstruction","label":"Reconstru\u00e7\u00e3o de raios","about":"Ligada reduz ru\u00eddo de reflexos e sombras tra\u00e7ados. Requer a biblioteca DLSS RR.","choices":["default","off","on"],"category":"NVIDIA e quadros","when":"Now","defaultValue":"off"},{"key":"rr_raw","label":"Reflexos brutos (experimental)","about":"Off mantem o caminho normal. Arm prepara o caminho experimental e mantem a imagem normal. On solicita o caminho bruto. Exige RR e um modo de titulo compativel. Reinicie para aplicar.","choices":["default","off","arm","on"],"category":"NVIDIA e quadros","when":"Start","defaultValue":"off"},{"key":"rr_raw_title","label":"Integracao de reflexos brutos","about":"Off usa Beer quando o caminho bruto e solicitado. Beer fixa o caminho bruto; Hooks permite alternar quando armado; Full mantem o caminho completo do titulo. Exige RR bruto armado e reinicializacao.","choices":["default","off","beer","hooks","full"],"category":"NVIDIA e quadros","when":"Start","defaultValue":"off"},{"key":"rr_raw_live","label":"Uso de reflexos brutos","about":"Boot segue a escolha inicial. On e Off solicitam a troca no proximo quadro se o caminho estiver armado e o modo do titulo permitir. Beer e Full restringem a troca.","choices":["default","off","on"],"category":"NVIDIA e quadros","when":"Now","defaultValue":"off"},{"key":"rr_preset","label":"Preset Ray Reconstruction","about":"Sugere o modelo do RR ao driver NVIDIA. A troca recria o recurso. O runtime pode ignorar presets sem suporte.","choices":["default","A","B","C","D","E","F","G","J","K","L","M"],"category":"NVIDIA e quadros","when":"Now","defaultValue":"E"},{"key":"frame_generation","label":"Gera\u00e7\u00e3o de quadros","about":"Gera quadros entre os reais. Requer upscaling. Desligado mostra s\u00f3 quadros reais. Pode aumentar a lat\u00eancia.","choices":["default","off","2x","3x","4x","5x","6x"],"category":"NVIDIA e quadros","when":"Now","defaultValue":"off"},{"key":"frame_generator","label":"Gerador de quadros","about":"Escolhe DLSS, FSR, XeSS ou MVFG. MVFG \u00e9 o gerador do port. Cada m\u00e9todo tem limites pr\u00f3prios de quadros e hardware.","choices":["default","dlss","fsr","xess","mvfg"],"category":"NVIDIA e quadros","when":"Now","defaultValue":"dlss"},{"key":"frame_camera","label":"C\u00e2mera da gera\u00e7\u00e3o de quadros","about":"Real usa a c\u00e2mera do jogo. Proje\u00e7\u00e3o usa pose neutra. Synced tenta capturar a c\u00e2mera do resolve da GPU e usa proje\u00e7\u00e3o e vetores sem captura v\u00e1lida. Muda ao vivo.","choices":["default","real","proje\u00e7\u00e3o","synced"],"category":"NVIDIA e quadros","when":"Now","defaultValue":"real"},{"key":"reflex","label":"NVIDIA Reflex","about":"Ligado reduz a lat\u00eancia em GPUs NVIDIA. Boost tamb\u00e9m mant\u00e9m o clock elevado, podendo aumentar o consumo.","choices":["default","off","on","boost"],"category":"NVIDIA e quadros","when":"Now","defaultValue":"on"},{"key":"frame_warp","label":"Reflex 2 Frame Warp","about":"Experimental. Requer RTX, nvngx_latewarp.dll e upscaling. DLSS FG ou sem FG; evita FSR/XeSS FG.","choices":["default","off","on"],"category":"NVIDIA e quadros","when":"Now","defaultValue":"on"},{"key":"frame_warp_reach","label":"Alcance do Frame Warp","about":"Limita a corre\u00e7\u00e3o da mira em graus. Valores altos podem borrar as bordas.","choices":["default","1.0","1.5","1.9","2.5","3.0","4.0"],"category":"NVIDIA e quadros","when":"Now","defaultValue":"1.9"},{"key":"mfg_unlocker","label":"MFG Unlocker","about":"Auto segue a configura\u00e7\u00e3o do launcher. On solicita o interposer externo configurado. Off impede seu carregamento. Reinicie para aplicar.","choices":["default","auto","on","off"],"category":"NVIDIA e quadros","when":"Start","defaultValue":"auto"},{"key":"neural_rendering","label":"Renderiza\u00e7\u00e3o neural","about":"Realce neural interno. Requer upscaler e runtime compat\u00edvel.","choices":["default","off","on"],"category":"Neural","when":"Now","defaultValue":"on"},{"key":"neural_rendering_backend","label":"Runtime neural","about":"Auto escolhe o runtime. NGX exige suporte da GPU; openNR usa a compatibilidade local. Reinicie ao mudar.","choices":["default","auto","nvidia ngx","opennr"],"category":"Neural","when":"Start","defaultValue":"auto"},{"key":"neural_rendering_model","label":"Rede neural","about":"A solicita Legacy; B solicita Small FP8. Padr\u00e3o segue o runtime. A troca recria o recurso neural e pode usar fallback.","choices":["default","A legacy","B small fp8"],"category":"Neural","when":"Now","defaultValue":"A legacy"},{"key":"neural_rendering_scale","label":"Modo geral neural","about":"Nativo usa 100% da resolu\u00e7\u00e3o do jogo. As porcentagens ajustam a resolu\u00e7\u00e3o do modelo neural.","choices":["default","native","25%","26%","27%","28%","29%","30%","31%","32%","33%","34%","35%","36%","37%","38%","39%","40%","41%","42%","43%","44%","45%","46%","47%","48%","49%","50%","51%","52%","53%","54%","55%","56%","57%","58%","59%","60%","61%","62%","63%","64%","65%","66%","67%","68%","69%","70%","71%","72%","73%","74%","75%","76%","77%","78%","79%","80%","81%","82%","83%","84%","85%","86%","87%","88%","89%","90%","91%","92%","93%","94%","95%","96%","97%","98%","99%"],"category":"Neural","when":"Now","defaultValue":"native"},{"key":"neural_style","label":"Estilo neural","about":"Solicita o estilo A, B ou C ao modelo neural. O runtime pode ignorar estilos sem suporte.","choices":["default","Style A","Style B","Style C"],"category":"Neural","when":"Now","defaultValue":"Style B"},{"key":"neural_intensity","label":"Intensidade neural","about":"Intensidade de 0 a 3. Acima de 1, o PortGB refor\u00e7a detalhes locais na composi\u00e7\u00e3o.","choices":["default","0","0.25","0.5","0.75","1","1.25","1.5","1.75","2","2.25","2.5","2.75","3"],"category":"Neural","when":"Now","defaultValue":"3"},{"key":"neural_structure","label":"Estrutura neural","about":"Ajusta a estrutura neural de 0 a 5. De 4 a 5, o refor\u00e7o local usa limites de lumin\u00e2ncia.","choices":["default","0","0.25","0.5","0.75","1","1.25","1.5","1.75","2","2.25","2.5","2.75","3","3.25","3.5","3.75","4","4.25","4.5","4.75","5"],"category":"Neural","when":"Now","defaultValue":"4"},{"key":"neural_tone","label":"Tom neural local","about":"Ajusta o tom local solicitado. O port usa zero por padr\u00e3o; o runtime usa um. Muda ao vivo.","choices":["default","-1","-0.75","-0.5","-0.25","0","0.25","0.5","0.75","1","1.25","1.5","1.75","2"],"category":"Neural","when":"Now","defaultValue":"2"},{"key":"neural_skin","label":"Estrutura de pele neural","about":"Ajusta a estrutura de pele. Menos 1 usa a decis\u00e3o autom\u00e1tica do modelo. Muda ao vivo.","choices":["default","-1","0","0.25","0.5","0.75","1","1.5","2"],"category":"Neural","when":"Now","defaultValue":"2"},{"key":"neural_auto_mask","label":"M\u00e1scara neural autom\u00e1tica","about":"Permite ao modelo usar sua m\u00e1scara autom\u00e1tica. A disponibilidade depende do runtime.","choices":["default","off","on"],"category":"Neural","when":"Now","defaultValue":"on"},{"key":"neural_keep_luma","label":"Preservar luz neural","about":"Mistura a luminosidade original. Em 0% o efeito neural mant\u00e9m a altera\u00e7\u00e3o de luz. Em 100% prioriza a luz original.","choices":["default","0%","25%","50%","75%","90%","100%"],"category":"Neural","when":"Now","defaultValue":"0%"},{"key":"neural_keep_color","label":"Preservar cor neural","about":"Mistura a cor original. Em 0% o efeito neural mant\u00e9m a altera\u00e7\u00e3o de cor. Em 100% prioriza a cor original.","choices":["default","0%","25%","50%","75%","90%","100%"],"category":"Neural","when":"Now","defaultValue":"0%"},{"key":"neural_temporal","label":"Guias temporais TAAU","about":"Usa profundidade e movimento reais no neural quando as dimens\u00f5es coincidem. Sem guias compat\u00edveis, usa o passe espacial. Pode aumentar uso de mem\u00f3ria e GPU.","choices":["default","off","on"],"category":"Neural","when":"Now","defaultValue":"on"},{"key":"neural_distance","label":"Dist\u00e2ncia do efeito neural","about":"Limita visualmente o efeito por profundidade em unidades da cena, com transi\u00e7\u00e3o suave. Sem profundidade v\u00e1lida, mant\u00e9m o efeito completo. O modelo continua processando a imagem inteira.","choices":["default","Sem limite","10","20","30","40","50","75","100","150","200","300","500","750","1000","1500","2000"],"category":"Neural","when":"Now","defaultValue":"Sem limite"},{"key":"neural_detail_gain","label":"Microcontraste local","about":"Refor\u00e7a detalhes locais na composi\u00e7\u00e3o, com ajuste de 0 a 1.","choices":["default","0","0.5","1"],"category":"Neural","when":"Now","defaultValue":"1"},{"key":"neural_edge_protection","label":"Prote\u00e7\u00e3o de bordas","about":"Reduz o refor\u00e7o local em bordas de alto contraste.","choices":["default","0%","25%","50%","75%","100%"],"category":"Neural","when":"Now","defaultValue":"75%"},{"key":"neural_shadow_protection","label":"Prote\u00e7\u00e3o de sombras","about":"Reduz o refor\u00e7o de detalhe em sombras.","choices":["default","0%","25%","50%","75%","100%"],"category":"Neural","when":"Now","defaultValue":"75%"},{"key":"neural_fade_start","label":"Transi\u00e7\u00e3o de dist\u00e2ncia","about":"Percentual da dist\u00e2ncia escolhida em que o efeito come\u00e7a a desaparecer. Depende de profundidade v\u00e1lida.","choices":["default","0%","25%","50%","60%","75%","85%","95%","99%"],"category":"Neural","when":"Now","defaultValue":"75%"},{"key":"neural_priority","label":"Manter neural na VRAM","about":"Tenta manter o neural interno ativo sob press\u00e3o de VRAM. Muda ao vivo. Pode causar pausas do driver ou falha de aloca\u00e7\u00e3o.","choices":["default","off","on"],"category":"Neural","when":"Now","defaultValue":"on"},{"key":"first_person","label":"Vis\u00e3o em primeira pessoa","about":"Alterna a vis\u00e3o a p\u00e9 e ao dirigir. F7 tamb\u00e9m alterna. Vers\u00e3o 1.0.2.1.","choices":["default","off","on"],"category":"C\u00e2mera","when":"Now","defaultValue":"off"},{"key":"fov_first_on_foot","label":"FOV 1\u00aa pessoa a p\u00e9","about":"Campo horizontal em graus a 16:9, na primeira pessoa a p\u00e9. Padr\u00e3o mant\u00e9m o jogo. O zoom permanece dispon\u00edvel.","choices":["default","70","71","72","73","74","75","76","77","78","79","80","81","82","83","84","85","86","87","88","89","90","91","92","93","94","95","96","97","98","99","100","101","102","103","104","105","106","107","108","109","110","111","112","113","114","115","116","117","118","119","120"],"category":"C\u00e2mera","when":"Now","defaultValue":"80"},{"key":"fov_first_vehicle","label":"FOV 1\u00aa pessoa em ve\u00edculo","about":"Campo horizontal em graus a 16:9, na primeira pessoa em ve\u00edculos. Padr\u00e3o mant\u00e9m o jogo. O zoom permanece dispon\u00edvel.","choices":["default","70","71","72","73","74","75","76","77","78","79","80","81","82","83","84","85","86","87","88","89","90","91","92","93","94","95","96","97","98","99","100","101","102","103","104","105","106","107","108","109","110","111","112","113","114","115","116","117","118","119","120"],"category":"C\u00e2mera","when":"Now","defaultValue":"80"},{"key":"fov_third_on_foot","label":"FOV 3\u00aa pessoa a p\u00e9","about":"Campo horizontal em graus a 16:9, na terceira pessoa a p\u00e9. Padr\u00e3o mant\u00e9m o jogo. O zoom permanece dispon\u00edvel.","choices":["default","70","71","72","73","74","75","76","77","78","79","80","81","82","83","84","85","86","87","88","89","90","91","92","93","94","95","96","97","98","99","100","101","102","103","104","105","106","107","108","109","110","111","112","113","114","115","116","117","118","119","120"],"category":"C\u00e2mera","when":"Now","defaultValue":"80"},{"key":"fov_third_vehicle","label":"FOV 3\u00aa pessoa em ve\u00edculo","about":"Campo horizontal em graus a 16:9, na terceira pessoa em ve\u00edculos. Padr\u00e3o mant\u00e9m o jogo. O zoom permanece dispon\u00edvel.","choices":["default","70","71","72","73","74","75","76","77","78","79","80","81","82","83","84","85","86","87","88","89","90","91","92","93","94","95","96","97","98","99","100","101","102","103","104","105","106","107","108","109","110","111","112","113","114","115","116","117","118","119","120"],"category":"C\u00e2mera","when":"Now","defaultValue":"75"},{"key":"texture_detail","label":"Detalhe de texturas","about":"Reduz n\u00edveis de textura carregados para economizar VRAM. Padr\u00e3o preserva a escolha do jogo.","choices":["default","full","1 level down","2 levels down"],"category":"Mundo","when":"Now","defaultValue":"full"},{"key":"vehicle_max_texture_quality","label":"Texturas de ve\u00edculos","about":"Limite de qualidade das texturas de ve\u00edculos. O efeito no runtime ainda precisa de teste. Padr\u00e3o mant\u00e9m a escolha do jogo.","choices":["default","low","medium","high","ultra"],"category":"Mundo","when":"Now","defaultValue":"medium"},{"key":"vehicle_lod_bias","label":"Detalhe de ve\u00edculos","about":"Solicita ao jogo um desvio no detalhe de ve\u00edculos. Valores negativos favorecem mais detalhe. O efeito depende do streaming.","choices":["default","-1","-0.5","0","0.5","1"],"category":"Mundo","when":"Now","defaultValue":"1"},{"key":"vehicle_hd_count","label":"Limite de ve\u00edculos HD","about":"Solicita ao jogo a quantidade de ve\u00edculos em alta defini\u00e7\u00e3o. Valores menores podem reduzir o detalhe. O efeito ainda precisa de teste na sess\u00e3o.","choices":["default","0","1","2","3","4","6","8"],"category":"Mundo","when":"Now","defaultValue":"0"},{"key":"draw_scale","label":"Dist\u00e2ncia de desenho","about":"Reduzir pode aliviar CPU ao desenhar menos objetos distantes.","choices":["default","20%","30%","40%","50%","60%","70%","80%","90%","100%","125%","150%"],"category":"Mundo","when":"Now","defaultValue":"70%"},{"key":"crowd_density","label":"Densidade de pedestres","about":"Ajusta a quantidade de pedestres. Reduzir pode aliviar a CPU.","choices":["default","0%","10%","25%","40%","50%","65%","75%","85%","100%","125%","150%"],"category":"Mundo","when":"Now","defaultValue":"75%"},{"key":"traffic_density","label":"Densidade de tr\u00e2nsito","about":"Ajusta a quantidade de ve\u00edculos. Reduzir pode aliviar a CPU.","choices":["default","0%","10%","25%","40%","50%","65%","75%","85%","100%","125%","150%"],"category":"Mundo","when":"Now","defaultValue":"50%"},{"key":"interior_scenario_ped_density","label":"NPCs de cen\u00e1rio em interiores","about":"Solicita ao jogo a densidade de cen\u00e1rios em interiores. 100% preserva o comportamento normal. Pedestres gerais e NPCs de miss\u00e3o podem ter controles pr\u00f3prios.","choices":["default","0%","10%","25%","40%","50%","65%","75%","85%","100%"],"category":"Mundo","when":"Now","defaultValue":"75%"},{"key":"parked_vehicle_density","label":"Densidade de ve\u00edculos estacionados","about":"Ajusta o multiplicador de ve\u00edculos estacionados usado pelo jogo. Seguir tr\u00e2nsito mant\u00e9m o comportamento anterior. A altera\u00e7\u00e3o vale para novas cria\u00e7\u00f5es.","choices":["default","0%","10%","25%","40%","50%","65%","75%","85%","100%","125%","150%"],"category":"Mundo","when":"Now","defaultValue":"50%"},{"key":"random_weather","label":"Clima aleat\u00f3rio","about":"Liga ou desliga a varia\u00e7\u00e3o autom\u00e1tica do clima.","choices":["default","off","on"],"category":"Mundo","when":"Now","defaultValue":"on"}],$=[{key:"empacotar_alias_melhor",label:"Empacotar aliases",about:"Compara arranjos do AliasPool durante a criação. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"heap_compacto",label:"Heap compacto",about:"Solicita a política de compactação do alocador. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"blocos_textura_16mb",label:"Blocos de textura de 16 MiB",about:"Seleciona blocos de textura maiores na inicialização. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"cache_mip_64mb",label:"Cache de mip de 64 MiB",about:"Habilita o cache de cópias de mip previsto no PortGB. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"reutilizar_slots_copia",label:"Reutilizar slots de cópia",about:"Permite a reutilização de slots conforme o runtime. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"iluminacao_estavel",label:"Iluminação estável",about:"Ativa a política de estabilidade da iluminação. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"liberar_sr_apos_rr",label:"Liberar SR após RR",about:"Permite liberar recursos de super-resolução após RR. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"barreiras_experimentais",label:"Barreiras experimentais",about:"Ativa a política experimental de barreiras. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"false"},{key:"menor_consumo",label:"Menor consumo",about:"Solicita a política de menor consumo de memória. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"ultrawide_auto",label:"Ultrawide automático",about:"Permite resolução ultrawide automática quando o F10 usa o padrão. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"false"},{key:"coleta_automatica",label:"Coleta automática",about:"Inicia o coletor local de métricas junto da sessão. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"medir_tempos_gpu",label:"Tempos da GPU",about:"Solicita medição de tempos de GPU. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"medir_memoria_recursos",label:"Medição de recursos",about:"Solicita amostras de memória dos recursos. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"false"},{key:"medir_copias_realocacao",label:"Medição de cópias",about:"Solicita amostras de cópias e realocações. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"false"},{key:"medir_neural_gpu",label:"Medição neural",about:"Solicita amostragem do passe neural. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"false"},{key:"rcas_hdr_em_blocos",label:"RCAS HDR em blocos",about:"Solicita o filtro HDR em blocos. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"true"},{key:"teste_sem_leitores",label:"Teste sem leitores",about:"Desativa a coleta automática durante a sessão. Requer nova sessão.",choices:["false","true"],file:"portgb",defaultValue:"false"},{key:"mfg_unlocker",label:"MFG Unlocker",about:"Auto carrega quando necessário. On carrega na inicialização. Off desativa.",choices:["auto","on","off"],file:"portgb",defaultValue:"auto"},{key:"paginas_grandes",label:"Páginas grandes",about:"Solicita páginas grandes quando o Windows permitir.",choices:["auto","on","off"],file:"portgb",defaultValue:"auto"},{key:"geometria_bloco_mb",label:"Bloco de geometria",about:"Tamanho dos blocos de geometria em MiB.",choices:["1","2","4"],file:"portgb",defaultValue:"4"},{key:"compartilhar_alias",label:"Compartilhar aliases",about:"Política de compartilhamento das cópias de alias.",choices:["auto","on","off"],file:"portgb",defaultValue:"auto"},{key:"paginas_grandes_mb",label:"Limite de páginas grandes",about:"Limite de memória física em MiB.",choices:["0","64","128","256","512","1024","2048","4096"],file:"portgb",defaultValue:"256"},{key:"orcamento_vram_mb",label:"Orçamento de VRAM",about:"Zero usa o orçamento do sistema. O limite se aplica à política do PortGB.",choices:["0","2048","3072","4096","6144","8192","10240","12288","16384","24576"],file:"portgb",defaultValue:"0"},{key:"stream_budget",label:"Orçamento de streaming",about:"Limite em MiB. Padrão usa a política do runtime.",choices:["default","1024","2048","2560","3072","4096","6144","8192","12288","16384"],file:"options",defaultValue:"default"}],w=document.querySelector("#app"),E=["Tela","Imagem","Reconstrução","NVIDIA e quadros","Câmera","Controles","Inicialização"],M=["Jogar","Mods","Configurações","Sistema","Registros"];let c="Jogar",v="Tela",p=localStorage.getItem("portgb-profile")==="series-s"?"series-s":"series-x",s=null,m=!1,k="",A=!1;const u=e=>String(e??"").replace(/[&<>"']/g,a=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"})[a]),x=e=>`<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${e}</svg>`,F=x('<path d="M8 5l12 7-12 7z" fill="currentColor" stroke="none"/>'),O={default:"Padrão",on:"Ligado",off:"Desligado",auto:"Automático",true:"Ligado",false:"Desligado",borderless:"Sem bordas",windowed:"Janela",native:"Nativo",quality:"Qualidade",balanced:"Equilibrado",performance:"Desempenho","ultra quality":"Ultra qualidade","ultra performance":"Ultra desempenho",full:"Completo","1 level down":"1 nível abaixo","2 levels down":"2 níveis abaixo","A legacy":"A Legado","B small fp8":"B Small FP8","nvidia ngx":"NVIDIA NGX",opennr:"openNR","Style A":"Estilo A","Style B":"Estilo B","Style C":"Estilo C",real:"Real",synced:"Sincronizada",cas:"CAS",rcas:"RCAS",jogo:"Jogo","câmera do jogo":"Câmera do jogo",boot:"Inicialização","modo comum":"Modo geral","DLSS where the card has it, else FSR":"DLSS ou FSR, conforme a GPU","DLSS sharpening strength":"Força da nitidez DLSS","DLSS filter":"Filtro DLSS",launcher:"Configuração inicial do launcher"},_=e=>O[e]??e;function G(e){const o={"modo comum":{key:"upscaler_mode",label:"modo geral"},"DLSS sharpening strength":{key:"upscaler_sharpening",label:"nitidez DLSS"},"DLSS filter":{key:"upscaler_sharpener",label:"filtro DLSS"}}[e];if(o){const t=s?.settings[o.key],r=t&&t!=="default"?t:B.find(l=>l.key===o.key)?.defaultValue;return r&&r!=="default"?`Padrão (${o.label}: ${_(r)})`:`Padrão (${o.label})`}return`Padrão (${e==="default"?"automático do runtime":_(e)})`}function n(e,a=!1){k=e,A=a;const o=document.querySelector("#notice");o&&(o.hidden=!e,o.className="notice"+(a?" error":""),o.textContent=e)}function V(){return!!s?.gameValid&&!!s.python&&!!s.runtime}function T(){return`<div class="titlebar" data-tauri-drag-region><div class="win-controls">
    <button class="win-btn" data-window="minimize" title="Minimizar" aria-label="Minimizar">─</button>
    <button class="win-btn" data-window="maximize" title="Maximizar" aria-label="Maximizar">□</button>
    <button class="win-btn close" data-window="close" title="Fechar" aria-label="Fechar">×</button>
  </div></div>
  <header class="top" data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region><img class="brand-mark" src="/brand/portgb-animado.gif" alt="PortGB The Flash" /></div>
    <nav class="nav" aria-label="Navegação"><span class="slab"></span>
      ${M.map(e=>`<button class="nv" data-page="${e}" aria-current="${c===e?"page":"false"}" aria-selected="${c===e}">${e}</button>`).join("")}
    </nav><div class="grow" data-tauri-drag-region></div>
    <div class="port-badge"><i></i> PORTGB</div>
  </header>`}function X(){return c!=="Configurações"?"":`<div class="tabs"><div class="tab-track"><span class="ul"></span>${E.map(e=>`<button class="tab" data-category="${e}" aria-selected="${e===v}">${e}</button>`).join("")}</div></div>`}function S(e,a){return`<div class="page-head"><h1 class="page-title">${e}</h1><p class="page-meta">${a}</p></div>`}function U(){return S("Jogar","Escolha o perfil e inicie o PortGB The Flash.")+`<section class="flash-hero"><div class="hero-art"><img src="/brand/portgb-animado.gif" alt="PortGB The Flash"></div>
    <div class="hero-caption"><span class="hero-kicker">PORTGB THE FLASH</span><span>Launcher para Windows</span></div></section>
  ${portgbSaveControl()}
  ${portgbPresenceControl()}
  <div class="section-title">Perfil do console</div>
  <div class="profile-grid">${[["series-x","Series X","Perfil Series X"],["series-s","Series S","Perfil Series S"]].map(([e,a,o])=>`<button class="profile-card ${p===e?"selected":""}" data-profile="${e}" aria-pressed="${p===e}">
      <span class="profile-icon">${x('<rect x="7" y="3" width="10" height="18" rx="2"/><path d="M10 7h4M10 17h4"/>')}</span>
      <span><strong>${a}</strong><small>${o}</small></span><span class="profile-check">${p===e?"●":""}</span></button>`).join("")}</div>
  ${portgbModeControl()}
  <div class="section-title">Preparação</div>
  <div class="flat-rows inset">${b("Arquivos do runtime",!!s?.runtime)}${b("Python",!!s?.python)}${b("Pasta do GTA",!!s?.gameValid)}</div>`}function b(e,a){return`<div class="check-row"><span>${e}</span><span class="status-pill ${a?"ok":"warn"}">${a?"Pronto":"Pendente"}</span></div>`}function H(){const e=v==="Inicialização",o=(e?$:B.filter(t=>t.category===v&&t.key!=="random_weather")).map(t=>{const r=e?s?.startup[t.key]:s?.settings[t.key],l="defaultValue"in t?String(t.defaultValue):"jogo",d=portgbEffectiveChoice(t,r??(t.choices.includes("default")?"default":l),e),D=e||"when"in t&&t.when==="Start"?"Requer nova sessão.":"when"in t&&t.when==="Now"?"Pode ser aplicada pelo runtime durante a sessão.":"",q=portgbChoices(t,d,e),R=false,P=e&&t.key==="coleta_automatica"&&!s?.collector?" Coletor local ausente. Reinstale para ativar.":"";return`<div class="setting-row"><div class="setting-info"><label class="setting-label" for="opt-${t.key}">${u(t.label)}</label>
      <div class="setting-desc">${u(t.about)} ${u(D)}${u(P)}</div></div>
      <div class="setting-control-cell"><div class="select-wrap"><select id="opt-${t.key}" data-option="${t.key}" ${e?'data-startup="true"':""} ${m||s?.running||R?"disabled":""}>
      ${q.map(h=>`<option value="${u(h)}" ${h===d?"selected":""} ${t.choices.includes(h)?"":"disabled"}>${u(portgbOptionLabel(t,h,e,l))}</option>`).join("")}
      </select></div></div></div>`}).join("");return S("Configurações","Padrão mostra a política inicial do F10. Valores herdados do jogo ou do monitor são resolvidos na sessão. Durante a partida, use F10 para alterar as opções.")+`<div class="flat-rows inset">${o}</div>`}function J(){return S("Sistema","Gerencie a localização do GTA e confira os arquivos usados pelo launcher.")+`<div class="section-title">Pasta do jogo</div><div class="system-card"><div class="setting-label">Executável do GTA</div>
    <p class="path-text">${u(s?.game||"Ainda não selecionado")}</p>
    <button class="btn primary" id="choose" ${m||s?.running?"disabled":""}>Selecionar executável</button></div>
    <div class="section-title">Instalação</div><div class="flat-rows inset">
    <div class="check-row"><span>PortGB</span><span class="path-text">${u(s?.root)}</span></div>
    ${b("Runtime",!!s?.runtime)}${b("Python",!!s?.python)}</div>`}function W(){return S("Registros","Última saída do processo iniciado pelo launcher.")+'<div class="system-card"><pre class="log-view" id="log-view">Carregando…</pre><button class="btn" id="refresh-log">Atualizar</button></div>'}function g(){w.innerHTML=`<div class="app-frame">${T()}${X()}
    <main class="canvas"><div class="canvas-inner"><div id="notice" class="notice ${A?"error":""}" ${k?"":"hidden"}>${u(k)}</div>
      <div id="pane">${c==="Jogar"?U():c==="Configurações"?portgbSettingsPage():c==="Sistema"?J():c==="Mods"?portgbModsPage():W()}</div>
    </div></main>
    <footer class="actionbar"><div class="foot-status"><span class="dot ${V()?"ok":"warn"}"></span>
      <strong>${s?.running?"Sessão em execução":V()?"Pronto para jogar":"Configure a instalação"}</strong>
      <span class="footer-detail">· ${p==="series-x"?"Series X":"Series S"}</span></div>
      ${s?.running?'<button class="btn" id="inspect-session">Ver sessão</button>':""}
      <button class="btn primary btn-launch" id="launch" ${!V()||s?.running||m?"disabled":""}>${F}<span>Jogar</span></button>
    </footer></div>`,N(),c==="Registros"&&I()}function N(){for(const[e,a]of[[".slab",'.nv[aria-selected="true"]'],[".ul",'.tab[aria-selected="true"]']]){const o=document.querySelector(e),t=document.querySelector(a);o&&t&&(o.style.setProperty("--x",t.offsetLeft+"px"),o.style.setProperty("--w",t.offsetWidth+"px"),o.classList.add("placed"))}}async function f(){s=await i("status"),s.message&&n(s.message)}async function I(){try{const e=await i("read_log"),a=document.querySelector("#log-view");a&&(a.textContent=e||"Nenhum registro disponível.")}catch(e){n(String(e),!0)}}async function y(e){if(!m){m=!0;try{await e()}catch(a){n(String(a),!0);try{await f()}catch{}}finally{m=!1,g()}}}w.addEventListener("click",e=>{const a=e.target.closest("button");if(a){if(a.dataset.window){i("window_action",{action:a.dataset.window}).catch(o=>n(String(o),!0));return}if(a.dataset.page){c=a.dataset.page,n(""),g();return}if(a.dataset.category){v=a.dataset.category,g();return}if(a.dataset.profile){p=a.dataset.profile,localStorage.setItem("portgb-profile",p),g();return}a.id==="choose"&&y(async()=>{const o=await z({title:"Selecione game_scarlett_master.exe",multiple:!1,filters:[{name:"Executável do GTA",extensions:["exe"]}]});typeof o=="string"&&(await i("select_game",{path:o}),await f(),n("Caminho do GTA salvo."))}),a.id==="launch"&&y(async()=>{n(""),await i("launch",{profile:p,noMods:portgbNoMods}),n("Aguardando a abertura do jogo...");const deadline=Date.now()+12e4;let opened=false,lastStatus=0;while(Date.now()<deadline){await new Promise(resolve=>setTimeout(resolve,1e3));const sessions=await i("residual_sessions");if(sessions.some(session=>session.visible===true)){opened=true;break}const now=Date.now();if(now-lastStatus>=5e3){lastStatus=now;const status=await i("status");if(!status.running)throw new Error(status.message||"O processo do jogo encerrou antes de abrir.")}}if(opened)await i("window_action",{action:"close"});else n("A janela do jogo não foi detectada em 2 minutos; o launcher continua aberto para você verificar os registros.",true)}),a.id==="refresh-log"&&I(),a.id==="inspect-session"&&y(async()=>{const o=await i("residual_sessions"),t=o.filter(d=>d.visible===!1);if(t.length!==1){n(t.length>1?"Há vários processos sem janela. Use Encerrar-Sessao-Residual.cmd com o PID desejado.":o.length?"A sessão tem janela visível ou a área de trabalho não pôde ser consultada. Feche-a normalmente.":"Nenhuma sessão encontrada."),await f();return}const r=t[0];await L(`O processo ${r.pid} está sem janela visível. Se você já fechou o jogo, pode encerrá-lo à força. Isso descarta dados ainda em memória.
${r.path}`,{title:"Encerrar sessão residual",kind:"warning",okLabel:"Encerrar processo",cancelLabel:"Cancelar"})&&(await i("close_residual_session",{pid:r.pid}),n("Processo residual encerrado."),await f())})}});w.addEventListener("change",e=>{const a=e.target;if(!a.dataset.option)return;const o=a.dataset.option,t=a.value;y(async()=>{if(a.dataset.startup){const r=await i("save_startup",{key:o,value:t});s&&(s.startup=r)}else{const r=await i("save_settings",{changes:{[o]:t}});s&&(s.settings=r)}n("Configuração salva.")})});window.addEventListener("resize",N);window.addEventListener("focus",()=>{if(!m&&s){const e=s.running;f().then(()=>{s?.running!==e&&g()}).catch(()=>{})}});f().then(g).catch(e=>{w.textContent="Falha ao abrir o launcher: "+String(e)});window.setInterval(()=>{if(m||!s?.running)return;const e=s.running;f().then(()=>{s?.running!==e&&g()}).catch(()=>{})},2e3);

// Integrado ao JavaScript do launcher PortGB durante a compilação.
let portgbMods = null, portgbNoMods = false;
let portgbPresence = null;
// O autoteste usa sua própria janela e nunca grava a seleção simulada.
if (new URLSearchParams(location.search).has('selftest')) {
  window.portgbTestIdle = () => { if (s) s.running = false; m = false; };
}
// A ordem é compartilhada com as categorias do F10.
// Os controles de população e distância ficam na mesma categoria do F10.
if (!E.includes('Mundo')) E.splice(E.indexOf('Câmera') + 1, 0, 'Mundo');
if (!E.includes('Neural')) E.splice(E.indexOf('NVIDIA e quadros') + 1, 0, 'Neural');
for (const item of B) {
  if (['texture_detail','draw_scale','crowd_density','traffic_density'].includes(item.key))
    item.category = 'Mundo';
  if (item.key === 'first_person') item.category = 'Câmera';
}
function portgbPresenceControl() {
  return '<div class="system-card portgb-presence"><label class="portgb-mode">' +
    '<input type="checkbox" data-portgb-presence ' +
    (s?.presence?.enabled ? 'checked ' : '') +
    (!s?.presence?.available || s?.running || m ? 'disabled' : '') +
    '> <span>Exibir no Discord</span></label>' +
    '<p class="page-meta">Mostra sua sessão de PortGB The Flash no Discord para desktop.</p></div>';
}
function portgbPreferredChoice(t, startup) {
  let saved = (startup ? s?.preferredStartup : s?.preferred)?.[t.key];
  if (t.key === 'neural_rendering_scale' && saved === '100%') saved = 'native';
  if (startup && t.key === 'stream_budget' && saved === 'default') return saved;
  if (saved && saved !== 'default' && t.choices.includes(saved)) return saved;
  if (!startup && t.key === 'rain_fix') return 'on';
  return t.defaultValue !== 'default' && t.choices.includes(t.defaultValue) ? t.defaultValue : null;
}
function portgbEffectiveChoice(t, value, startup) {
  if (t.key === 'neural_rendering_scale' && value === '100%') value = 'native';
  if (t.key === 'resolution' && value === 'default') return value;
  if (t.key.startsWith('neural_') && !t.choices.includes(value)) value = 'default';
  return value === 'default' ? (portgbPreferredChoice(t, startup) ?? value) : value;
}
function portgbOptionLabel(t, value, startup, fallback) {
  const preferred = portgbPreferredChoice(t, startup);
  if (t.key === 'resolution' && value === 'default') return 'Padrão do jogo';
  if (t.key === 'resolution' && value === preferred) return _(value);
  if (startup && ((t.key === 'orcamento_vram_mb' && value === '0')
      || (t.key === 'stream_budget' && value === 'default'))) {
    return preferred === value ? 'Padrão (Automático)' : 'Automático';
  }
  if (value === 'default') return G(fallback === 'default' ? 'auto' : fallback);
  return value === preferred ? 'Padrão (' + _(value) + ')' : _(value);
}
function portgbChoices(t, value, startup) {
  const preferred = portgbPreferredChoice(t, startup);
  // Preserve a ordem do catálogo e mantenha a escolha concreta em sua posição.
  const choices = [...new Set(t.choices)].filter(x => x !== 'default');
  if (t.key === 'resolution' && t.choices.includes('default')) choices.unshift('default');
  else if ((!preferred || (startup && t.key === 'stream_budget')) && t.choices.includes('default')) choices.push('default');
  if (!choices.includes(value) && value !== 'default' && !t.key.startsWith('neural_')) choices.push(value);
  return choices;
}
async function portgbRestorePreferred() {
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<form><h2>Restaurar padrões PortGB</h2>' +
    '<p>Suas configurações atuais de imagem, controles e mods serão substituídas pelos padrões PortGB.</p>' +
    '<div class="portgb-config-actions"><button type="button" data-cancel>Cancelar</button>' +
    '<button class="btn" type="submit">Restaurar</button></div></form>';
  const close = () => { dialog.close(); dialog.remove(); };
  dialog.querySelector('[data-cancel]').onclick = close;
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.querySelector('form').onsubmit = async e => {
    e.preventDefault();
    try {
      await i('portgb_restore_preferred');
      portgbMods = null;
      await f(); g(); n('Padrões PortGB restaurados.'); close();
    } catch (error) { n(String(error.message || error), true); close(); }
  };
  document.body.append(dialog); dialog.showModal();
}
function portgbKeyName(v) {
  if (!v) return 'Sem tecla';
  if (v >= 65 && v <= 90 || v >= 48 && v <= 57) return String.fromCharCode(v);
  if (v >= 96 && v <= 105) return 'NUMPAD' + (v - 96);
  if (v >= 112 && v <= 135) return 'F' + (v - 111);
  return ({1:'Mouse esquerdo',2:'Mouse direito',4:'Mouse do meio',5:'Mouse X1',6:'Mouse X2',8:'Backspace',9:'Tab',13:'Enter',16:'Shift',17:'Ctrl',18:'Alt',32:'Espaço',
    33:'Page Up',34:'Page Down',35:'End',36:'Home',37:'←',38:'↑',39:'→',40:'↓',
    106:'NUMPAD *',107:'NUMPAD +',109:'NUMPAD -',110:'NUMPAD .',111:'NUMPAD /',
    160:'Shift esquerdo',161:'Shift direito',162:'Ctrl esquerdo',163:'Ctrl direito',
    164:'Alt esquerdo',165:'Alt direito',186:';',187:'=',188:',',189:'-',190:'.',
    191:'/',219:'[',220:'barra',221:']',222:"'"})[v] || ('VK ' + v);
}
function portgbEventKey(e) {
  const code = e.code || '';
  if (/^Numpad[0-9]$/.test(code)) return 96 + Number(code.slice(-1));
  const special = {NumpadMultiply:106,NumpadAdd:107,NumpadSubtract:109,NumpadDecimal:110,
    NumpadDivide:111,ShiftLeft:160,ShiftRight:161,ControlLeft:162,ControlRight:163,
    AltLeft:164,AltRight:165};
  return special[code] || e.keyCode || 0;
}
function portgbSetKey(button, value) {
  button.dataset.vk = String(value);
  button.textContent = portgbKeyName(value);
  button.classList.remove('capturing');
}
function portgbModeControl() {
  return '<label class="portgb-mode"><input type="checkbox" data-portgb-mode ' +
    (portgbNoMods ? 'checked' : '') + (s?.running || m ? ' disabled' : '') +
    '> <span>Jogar sem mods nesta sessão</span></label>';
}
function portgbModsPage() {
  let rows = '';
  for (const mod of portgbMods || []) {
    if (mod.id === 'viscord') continue;
    rows += '<div class="portgb-mod-row"><span><strong>' + u(mod.nome) +
      '</strong><small>' + u(mod.descricao) + (mod.completo ? '' : ' · Arquivos incompletos') +
      '</small></span><div class="portgb-mod-controls"><button type="button" class="portgb-gear" ' +
      'data-portgb-info="' + u(mod.id) + '" aria-label="Informações de ' + u(mod.nome) + '" title="Informações">ⓘ</button>' +
      '<button type="button" class="portgb-gear" ' +
      'data-portgb-config="' + u(mod.id) + '" aria-label="Configurar ' + u(mod.nome) + '" title="Configurar">⚙</button>' +
      '<label class="portgb-switch"><input type="checkbox" aria-label="Ativar ' + u(mod.nome) +
      '" data-portgb-mod="' + u(mod.id) + '" ' +
      (mod.enabled ? 'checked' : '') + (s?.running || m ? ' disabled' : '') + '></label></div></div>';
  }
  const disabled = s?.running || m ? ' disabled' : '';
  return S('Mods', 'Escolha os mods para a próxima inicialização.') +
    '<div class="system-card">' + portgbModeControl() +
    '<p class="page-meta">O modo sem mods preserva suas seleções para a próxima sessão normal.</p></div>' +
    '<div class="section-title">Mods instalados</div><div class="system-card">' +
    '<div class="portgb-mod-actions"><button class="btn" data-portgb-action="all"' + disabled +
    '>Ativar todos</button><button class="btn" data-portgb-action="none"' + disabled +
    '>Desativar todos</button></div>' +
    (portgbMods ? rows : '<p class="page-meta">Carregando mods…</p>') +
    '</div><p class="page-meta">As marcações são a seleção para a próxima sessão. O carregamento de cada mod depende do VISE. As alterações são aplicadas ao iniciar o jogo.</p>';
}
async function portgbConfigureMod(id) {
  if (s?.running || m) { n('Feche a sessão para alterar as opções.', true); return; }
  const mod = (portgbMods || []).find(x => x.id === id) ||
    (id === 'living-traffic' ? {nome:'Living Leonida'} : null);
  if (!mod) return;
  let config;
  try { config = await i('portgb_mod_config_get', { id }); }
  catch (e) { n(String(e), true); return; }
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<form><div class="portgb-config-head"><div><small>CONFIGURAÇÕES DO MOD</small>' +
    '<h2>' + u(mod.nome) + '</h2></div><button type="button" data-close aria-label="Fechar">×</button></div>' +
    '<div class="portgb-config-fields"></div><p class="portgb-config-error" role="alert"></p>' +
    '<div class="portgb-config-actions"><button type="button" data-reset>Restaurar padrões</button>' +
    '<button type="button" data-close>Cancelar</button><button type="submit" class="btn">Salvar</button></div></form>';
  const fields = dialog.querySelector('.portgb-config-fields');
  if (!config.fields.length) {
    fields.textContent = 'Este mod não expõe opções configuráveis pelo launcher nesta versão.';
    dialog.querySelector('[data-reset]').hidden = true;
    dialog.querySelector('[type=submit]').hidden = true;
  }
  for (const field of config.fields) {
    const label = document.createElement('label');
    label.className = 'portgb-config-field';
    const text = document.createElement('span');
    text.textContent = field.label;
    label.append(text);
    let control;
    if (field.type === 'bool') {
      control = document.createElement('input');
      control.type = 'checkbox';
      control.checked = config.values[field.key];
    } else if (field.type === 'key') {
      control = document.createElement('button');
      control.type = 'button';
      control.className = 'portgb-key-capture';
      portgbSetKey(control, config.values[field.key]);
    } else if (field.type === 'number') {
      control = document.createElement('input');
      control.type = 'number';
      [control.min, control.max, control.step] = field.options.map(String);
      control.value = String(config.values[field.key]);
    } else {
      control = document.createElement('select');
      for (const value of field.options) {
        const option = document.createElement('option');
        option.value = String(value); option.textContent = String(value);
        control.append(option);
      }
      control.value = String(config.values[field.key]);
    }
    control.dataset.field = field.key;
    label.append(control); fields.append(label);
  }
  const close = () => { dialog.close(); dialog.remove(); };
  const submit = dialog.querySelector('[type=submit]');
  const readValues = () => {
    const values = {};
    for (const field of config.fields) {
      const control = fields.querySelector('[data-field="' + field.key + '"]');
      values[field.key] = field.type === 'key' ? Number(control.dataset.vk) :
        field.type === 'number' ? Number(control.value) :
        field.type === 'bool' ? control.checked :
        field.options.find(v => String(v) === control.value);
    }
    return values;
  };
  const refreshDirty = () => {
    const values = readValues();
    let dirty = false;
    for (const field of config.fields) {
      const changed = values[field.key] !== config.values[field.key];
      fields.querySelector('[data-field="' + field.key + '"]').closest('label').classList.toggle('changed', changed);
      dirty ||= changed;
    }
    submit.disabled = !dirty;
    submit.classList.toggle('dirty', dirty);
  };
  fields.addEventListener('input', refreshDirty);
  fields.addEventListener('change', refreshDirty);
  let capturing = null;
  const stopCapture = () => {
    if (!capturing) return;
    portgbSetKey(capturing, Number(capturing.dataset.vk));
    capturing = null;
  };
  fields.querySelectorAll('.portgb-key-capture').forEach(button => {
    button.addEventListener('click', () => {
      stopCapture(); capturing = button;
      button.classList.add('capturing');
      button.textContent = 'Pressione uma tecla ou botão do mouse… Esc cancela · Delete remove';
    });
  });
  let suppressMouseUntil = 0;
  dialog.addEventListener('pointerdown', e => {
    if (!capturing) { suppressMouseUntil = 0; return; }
    if (e.pointerType !== 'mouse') return;
    const vk = [1, 4, 2, 5, 6][e.button];
    if (!vk) return;
    e.preventDefault(); e.stopImmediatePropagation();
    suppressMouseUntil = Date.now() + 500;
    portgbSetKey(capturing, vk); capturing = null; refreshDirty();
  }, true);
  for (const type of ['click', 'auxclick', 'contextmenu']) {
    dialog.addEventListener(type, e => {
      if (Date.now() < suppressMouseUntil) {
        e.preventDefault(); e.stopImmediatePropagation();
      }
    }, true);
  }
  dialog.addEventListener('keydown', e => {
    if (!capturing) return;
    e.preventDefault(); e.stopImmediatePropagation();
    if (e.repeat) return;
    if (e.key === 'Escape') { stopCapture(); return; }
    if (e.key === 'Delete') { portgbSetKey(capturing, 0); capturing = null; refreshDirty(); return; }
    const vk = portgbEventKey(e);
    if (vk > 0 && vk <= 254 && vk !== 27 && vk !== 46) {
      portgbSetKey(capturing, vk); capturing = null; refreshDirty();
    }
  }, true);
  dialog.querySelectorAll('[data-close]').forEach(b => b.addEventListener('click', close));
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.querySelector('[data-reset]').addEventListener('click', () => {
    stopCapture();
    for (const field of config.fields) {
      const control = fields.querySelector('[data-field="' + field.key + '"]');
      if (field.type === 'key') portgbSetKey(control, config.defaults[field.key]);
      else if (field.type === 'bool') control.checked = config.defaults[field.key];
      else control.value = String(config.defaults[field.key]);
    }
    refreshDirty();
  });
  dialog.querySelector('form').addEventListener('submit', async e => {
    e.preventDefault();
    const values = readValues();
    if (submit.disabled) return;
    submit.disabled = true;
    try {
      await i('portgb_mod_config_save', { id, values });
      close(); n('Configurações do mod salvas.');
    } catch (error) {
      dialog.querySelector('.portgb-config-error').textContent = String(error.message || error);
    } finally { if (dialog.isConnected) refreshDirty(); }
  });
  document.body.append(dialog);
  dialog.showModal();
  refreshDirty();
}
async function portgbLoadMods() {
  try {
    portgbMods = await i('portgb_mods_list');
    if (c === 'Mods') g();
  } catch (e) { n(String(e), true); }
}
async function portgbSaveMods(id, enabled, all) {
  if (!portgbMods || s?.running || m) return;
  const choices = Object.fromEntries(portgbMods.map(x => [x.id, x.enabled]));
  if (all) {
    for (const mod of portgbMods) {
        choices[mod.id] = enabled && mod.completo;
    }
  } else {
    choices[id] = enabled;
  }
  if (choices.prone && !choices.menu) {
    if (id === 'menu' || all) choices.prone = false;
    else {
      n('ProneToggle precisa do VISE Menu. Ative o VISE Menu se quiser usar esse mod.', true);
      g();
      return;
    }
  }
  await y(async () => {
    await i('portgb_mods_save', { choices });
    portgbMods = await i('portgb_mods_list');
    n('Seleção de mods salva.');
  });
}
function portgbModInfo(id) {
  const mod = (portgbMods || []).find(x => x.id === id);
  if (!mod) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  const title = document.createElement('h2');
  title.textContent = mod.nome;
  const status = document.createElement('p');
  status.textContent = 'Aguardando teste individual. A explicação detalhada será preparada após validarmos este mod no jogo.';
  const close = document.createElement('button');
  close.type = 'button'; close.className = 'btn'; close.textContent = 'Fechar';
  close.onclick = () => { dialog.close(); dialog.remove(); };
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.append(title, status, close); document.body.append(dialog); dialog.showModal();
}
w.addEventListener('click', e => {
  const button = e.target.closest('button');
  if (!button) return;
  if (button.hasAttribute('data-portgb-restore')) { void portgbRestorePreferred(); return; }
  if (button.dataset.portgbInfo) { portgbModInfo(button.dataset.portgbInfo); return; }
  if (button.dataset.portgbConfig) { void portgbConfigureMod(button.dataset.portgbConfig); return; }
  if (button.dataset.page === 'Mods') void portgbLoadMods();
  if (button.dataset.portgbAction) void portgbSaveMods('', button.dataset.portgbAction === 'all', true);
});
w.addEventListener('change', e => {
  const input = e.target;
  if (!(input instanceof HTMLInputElement)) return;
  if (input.hasAttribute('data-portgb-presence') || input.hasAttribute('data-portgb-weather')) {
    const presence = input.hasAttribute('data-portgb-presence');
    const enabled = input.checked;
    void y(async () => {
      try {
        await i(presence ? 'portgb_presence_save' : 'portgb_weather_save', {enabled});
        if (presence) s.presence.enabled = enabled; else s.weather = enabled;
        portgbMods = null;
        n('Configuração salva.');
      } finally { g(); }
    });
    return;
  }
  if (input.hasAttribute('data-portgb-mode')) {
    portgbNoMods = input.checked;
    g();
  } else if (input.dataset.portgbMod) {
    void portgbSaveMods(input.dataset.portgbMod, input.checked, false);
  }
});

// Controles de câmera e mundo usam as mesmas linhas das configurações existentes.
function portgbSettingRow(label, desc, control) {
  return '<div class="setting-row"><div class="setting-info"><span class="setting-label">' + u(label) +
    '</span><div class="setting-desc">' + u(desc) + '</div></div><div class="setting-control-cell">' +
    control + '</div></div>';
}
function portgbSettingSelect(id, values, current) {
  return '<div class="select-wrap"><select data-portgb-setting="' + u(id) + '" ' +
    (s?.running || m ? 'disabled' : '') + '>' + values.map(value =>
      '<option value="' + u(String(value)) + '" ' + (value === current ? 'selected' : '') + '>' +
      (typeof value === 'boolean' ? (value ? 'Ligado' : 'Desligado') : u(String(value))) + '</option>').join('') +
    '</select></div>';
}
function portgbSettingsPage() {
  let content = v === 'Controles' ? portgbControlsPage() : H(), rows = '';
  if (v === 'Câmera') {
    const key = Number(s?.settings?.portgb_first_person_key ?? 118);
    rows += portgbSettingRow('Tecla da primeira pessoa',
      'Alterna a visão em primeira pessoa. Padrão F7. Escolha uma tecla livre para evitar conflitos.',
      '<button type="button" class="portgb-key-capture" data-portgb-camera-key ' +
      (s?.running || m ? 'disabled' : '') + '>' + u(portgbKeyName(key)) + '</button>');
  } else if (v === 'Mundo') {
    rows += portgbSettingRow('Clima aleatório', 'Liga ou desliga a variação automática do clima.',
      portgbSettingSelect('weather', [false, true], !!s?.weather));
  }
  if (rows) {
    const end = content.lastIndexOf('</div>');
    content = content.slice(0, end) + rows + content.slice(end);
  }
  return content + '<div class="section-title">Perfil PortGB</div><div class="system-card">' +
    '<strong>Padrões PortGB</strong><p class="page-meta">Restaura os padrões definidos para o launcher e o F10.</p>' +
    '<button type="button" class="btn" data-portgb-restore ' + (s?.running || m ? 'disabled' : '') +
    '>Restaurar padrões PortGB</button></div>';
}
function portgbControlsPage() {
  const labels = {'0':'Desligado','1':'Ligado',off:'Desligado',on:'Ligado',auto:'Automático',
    keys:'Teclado',xbox:'Xbox',playstation:'PlayStation',tap:'Toque',holda:'Segurar A',click:'Clique',hold:'Segurar direcional'};
  const rows = (s?.controls || []).map(item => {
    const values = [...new Set([...item.choices, item.value])];
    const options = values.map(value => '<option value="' + u(value) + '" ' +
      (value === item.value ? 'selected' : '') + (item.choices.includes(value) ? '' : ' disabled') + '>' +
      u((value === item.preferred ? 'Padrão (' : '') + (labels[value] || value) +
        (value === item.preferred ? ')' : '')) + '</option>').join('');
    return portgbSettingRow(item.label, item.about, '<div class="select-wrap"><select data-portgb-control="' +
      u(item.key) + '" ' + (s?.running || m ? 'disabled' : '') + '>' + options + '</select></div>');
  }).join('');
  return S('Configurações', 'Controles compartilhados com o F10.') + '<div class="flat-rows inset">' + rows + '</div>';
}
w.addEventListener('change', e => {
  const control = e.target;
  if (!(control instanceof HTMLSelectElement) || !control.dataset.portgbControl) return;
  const key = control.dataset.portgbControl, value = control.value;
  void y(async () => { await i('portgb_control_save', {key, value}); await f(); n('Controle salvo.'); });
});
w.addEventListener('change', e => {
  const control = e.target;
  if (!(control instanceof HTMLSelectElement) || !control.dataset.portgbSetting) return;
  const id = control.dataset.portgbSetting, value = control.value;
  void y(async () => {
    if (id === 'weather') await i('portgb_weather_save', {enabled: value === 'true'});
    await f(); n('Configuração salva.');
  });
});
w.addEventListener('click', e => {
  const button = e.target.closest('[data-portgb-camera-key]');
  if (!button || button.disabled) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<h2>Tecla da primeira pessoa</h2><p>Pressione uma tecla. Esc cancela e Delete remove o atalho.</p>';
  const close = () => { dialog.close(); dialog.remove(); };
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.addEventListener('keydown', event => {
    event.preventDefault(); event.stopPropagation();
    if (event.repeat) return;
    if (event.key === 'Escape') { close(); return; }
    const key = event.key === 'Delete' ? 0 : portgbEventKey(event);
    if ((!key && event.key !== 'Delete') || key > 254 || key === 27 || key === 46) return;
    close();
    void y(async () => { await i('portgb_camera_key_save', {key}); await f(); n('Tecla salva.'); });
  }, true);
  document.body.append(dialog); dialog.showModal();
});

// A seleção é aplicada no próximo início. Cada perfil usa uma pasta própria.
function portgbSaveControl() {
  const saves = s?.saves;
  if (!saves) return '';
  const disabled = s?.running || m || !saves.supported;
  const current = saves.items.find(item => item.id === saves.selected);
  return '<div class="section-title">Jogadas</div><div class="system-card">' +
    '<strong>Selecionar jogada</strong><p class="page-meta">Escolha o save antes de abrir o jogo. A jogada original permanece na pasta original.</p>' +
    '<div class="select-wrap"><select data-portgb-save-select ' + (disabled ? 'disabled' : '') + '>' +
    saves.items.map(item => '<option value="' + u(item.id) + '" ' +
      (item.id === saves.selected ? 'selected' : '') + '>' + u(item.name) + '</option>').join('') + '</select></div>' +
    '<div class="portgb-mod-actions"><button type="button" class="btn" data-portgb-save-new ' + (disabled ? 'disabled' : '') + '>Nova jogada</button>' +
    '<button type="button" class="btn" data-portgb-save-import ' + (disabled ? 'disabled' : '') + '>Importar jogada</button>' +
    '<button type="button" class="btn" data-portgb-save-backup ' + (s?.running || m || !current?.files ? 'disabled' : '') + '>Fazer backup</button>' +
    '<button type="button" class="btn" data-portgb-save-delete ' + (disabled || (current?.id === 'original' && !current?.files) ? 'disabled' : '') + '>Apagar jogada</button></div>' +
    (!saves.supported ? '<p class="page-meta">A revisão do runtime para perfis ainda não está disponível.</p>' : '') + '</div>';
}
function portgbDeleteSave() {
  if (s?.running || m || !s?.saves?.supported) return;
  const current = s.saves.items.find(item => item.id === s.saves.selected);
  if (!current) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<form><h2>Apagar jogada</h2><p data-description></p>' +
    '<p>Uma cópia verificada será guardada em lixo/arquivos/jogadas-excluidas.</p>' +
    '<p class="portgb-config-error" role="alert"></p><div class="portgb-config-actions">' +
    '<button type="button" data-close>Cancelar</button><button type="submit" class="btn">Confirmar exclusão</button></div></form>';
  dialog.querySelector('[data-description]').textContent = 'Deseja apagar a jogada “' + current.name + '” da lista?';
  const close = () => { dialog.close(); dialog.remove(); };
  dialog.querySelector('[data-close]').onclick = close;
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.querySelector('form').onsubmit = async event => {
    event.preventDefault();
    const button = dialog.querySelector('[type=submit]'); button.disabled = true;
    try {
      await i('portgb_saves_delete', {id: current.id, confirmation: current.id});
      close(); await f(); g(); n('Jogada removida da lista e arquivada.');
    } catch (error) {
      dialog.querySelector('.portgb-config-error').textContent = String(error.message || error);
      button.disabled = false;
    }
  };
  document.body.append(dialog); dialog.showModal();
}
function portgbImportSave() {
  if (s?.running || m || !s?.saves?.supported) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<form><h2>Importar jogada</h2><p>Escolha a pasta saves do outro port. Uma cópia será criada sem alterar a origem.</p>' +
    '<label class="portgb-config-field"><span>Nome da jogada</span><input name="name" maxlength="60" required autofocus></label>' +
    '<div class="portgb-config-actions"><button type="button" data-browse>Escolher pasta</button></div><p class="path-text" data-path>Nenhuma pasta selecionada.</p>' +
    '<p class="portgb-config-error" role="alert"></p><div class="portgb-config-actions"><button type="button" data-close>Cancelar</button>' +
    '<button type="submit" class="btn" disabled>Importar</button></div></form>';
  let folder = null;
  const close = () => { dialog.close(); dialog.remove(); };
  dialog.querySelector('[data-close]').onclick = close;
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.querySelector('[data-browse]').onclick = async () => {
    try {
      const selected = await z({directory:true,multiple:false});
      if (!selected) return;
      folder = selected;
      dialog.querySelector('[data-path]').textContent = folder;
      dialog.querySelector('[type=submit]').disabled = false;
    } catch (error) { dialog.querySelector('.portgb-config-error').textContent = String(error.message || error); }
  };
  dialog.querySelector('form').onsubmit = async event => {
    event.preventDefault();
    if (!folder) return;
    const button = dialog.querySelector('[type=submit]'); button.disabled = true;
    try {
      await i('portgb_saves_import', {name: event.currentTarget.elements.name.value, folder});
      close(); await f(); g(); n('Jogada importada e selecionada.');
    } catch (error) {
      dialog.querySelector('.portgb-config-error').textContent = String(error.message || error);
      button.disabled = false;
    }
  };
  document.body.append(dialog); dialog.showModal();
}
function portgbNewSave() {
  if (s?.running || m || !s?.saves?.supported) return;
  const current = s.saves.items.find(item => item.id === s.saves.selected);
  const dialog = document.createElement('dialog');
  dialog.className = 'portgb-config-dialog';
  dialog.innerHTML = '<form><h2>Nova jogada</h2><p>Crie uma pasta independente para seus saves.</p>' +
    '<label class="portgb-config-field"><span>Nome da jogada</span><input name="name" maxlength="60" required autofocus></label>' +
    '<label class="portgb-config-field"><span>Copiar a jogada selecionada</span><input name="copy" type="checkbox" ' +
    (current?.files ? '' : 'disabled') + '></label><p class="portgb-config-error" role="alert"></p>' +
    '<div class="portgb-config-actions"><button type="button" data-close>Cancelar</button><button type="submit" class="btn">Criar</button></div></form>';
  const close = () => { dialog.close(); dialog.remove(); };
  dialog.querySelector('[data-close]').onclick = close;
  dialog.addEventListener('cancel', () => dialog.remove());
  dialog.querySelector('form').onsubmit = async event => {
    event.preventDefault();
    const form = event.currentTarget, button = form.querySelector('[type=submit]');
    button.disabled = true;
    try {
      await i('portgb_saves_create', {name: form.elements.name.value,
        copyFrom: form.elements.copy.checked ? current.id : null});
      close(); await f(); g(); n('Nova jogada selecionada.');
    } catch (error) {
      dialog.querySelector('.portgb-config-error').textContent = String(error.message || error);
      button.disabled = false;
    }
  };
  document.body.append(dialog); dialog.showModal();
}
w.addEventListener('change', event => {
  const control = event.target;
  if (!(control instanceof HTMLSelectElement) || !control.hasAttribute('data-portgb-save-select')) return;
  const id = control.value;
  void y(async () => { await i('portgb_saves_select', {id}); await f(); n('Jogada selecionada.'); });
});
w.addEventListener('click', event => {
  const button = event.target.closest('button');
  if (!button || button.disabled) return;
  if (button.hasAttribute('data-portgb-save-new')) portgbNewSave();
  if (button.hasAttribute('data-portgb-save-import')) portgbImportSave();
  if (button.hasAttribute('data-portgb-save-delete')) portgbDeleteSave();
  if (button.hasAttribute('data-portgb-save-backup'))
    void y(async () => { await i('portgb_saves_backup'); await f(); n('Backup verificado salvo em lixo/arquivos/saves.'); });
});
