"""Chips de resumen de la cabecera de la página."""
from .comun import chip, fmt


def ultimos_bench_v2(bv2):
    """Últimas mediciones de bench-v2 (glory-harness, CLI opencode, 2.º modelo y calibración V49)."""
    if not bv2:
        return None, None, None, None, None
    gh_v66 = bv2.get("glory_harness_v66")
    gh_v74 = bv2.get("glory_harness_v74")
    gh_v82 = bv2.get("glory_harness_v82")
    gh_v94 = bv2.get("glory_harness_v94")
    gh_v102 = bv2.get("glory_harness_v102")
    gh_v104 = bv2.get("glory_harness_v104")
    gh_v106 = bv2.get("glory_harness_v106")
    gh_ult = gh_v106 or gh_v104 or gh_v102 or gh_v94 or gh_v82 or gh_v74 or gh_v66
    gh_ult_ver = "V106" if gh_v106 else ("V104" if gh_v104 else ("V102" if gh_v102 else ("V94" if gh_v94 else ("V82" if gh_v82 else ("V74" if gh_v74 else "V66")))))
    cal_v50 = bv2.get("calibracion_opencode_go")
    oc_bench = bv2.get("opencode_cli_bench_v102") or bv2.get("opencode_cli_bench_v94") or bv2.get("opencode_cli_bench_v82") or bv2.get("opencode_cli_bench_v74") or bv2.get("opencode_cli_bench_v66")
    sm_ult = bv2.get("segundo_modelo_v102") or bv2.get("segundo_modelo_v94") or bv2.get("segundo_modelo_v82") or bv2.get("segundo_modelo_v74") or bv2.get("segundo_modelo_v66")
    return gh_ult, gh_ult_ver, oc_bench, sm_ult, cal_v50


def _mide(lado, tareas):
    return lado.get("pass_at_1", lado["pasan"] / tareas)


def balance_ab(bv2):
    if not (bv2 and bv2.get("ab_sentinela")):
        return ""
    experimentos = [bv2["ab_sentinela"]]
    for clave in ("ab_sentinela_v42", "ab_sentinela_v66", "ab_sentinela_v74", "ab_sentinela_v82", "ab_sentinela_v94", "ab_sentinela_v102"):
        if bv2.get(clave):
            experimentos.append(bv2[clave])
    ganados = perdidos = empates = 0
    for datos in experimentos:
        if _mide(datos["on"], datos["tareas"]) > _mide(datos["off"], datos["tareas"]):
            ganados += 1
        elif _mide(datos["on"], datos["tareas"]) < _mide(datos["off"], datos["tareas"]):
            perdidos += 1
        else:
            empates += 1
    return f"A/B sentinela: gana {ganados} · pierde {perdidos}" + (f" · empata {empates}" if empates else "")


def chips_resumen(gh, bv2):
    gh_ult, gh_ult_ver, oc_bench, sm_ult, cal_v50 = ultimos_bench_v2(bv2)
    ab_balance = balance_ab(bv2)
    bv3 = gh.get("bench_v3")
    chip_v3 = ""
    if bv3:
        g3, o3 = bv3["glory_harness"], bv3["opencode_cli"]
        chip_v3 = chip("win" if g3["corridas_ok"] >= o3["corridas_ok"] else "loss", f"bench-v3 glory-harness {g3['pasan']}/9 vs opencode CLI {o3['pasan']}/9 (n=3)")
    return "".join([
        chip("win", f"Prompt {gh['system_prompt_tokens']} vs 194 tok"),
        chip("win", f"Tools {fmt(gh['tool_schema_tokens'])} vs 4 486 tok"),
        chip("win", f"RAM headless {gh['ram_sesion_adicional_mib']['headless']} vs 0.62 MiB"),
        chip("win" if gh["ram_sesion_adicional_mib"]["interactiva"] < 6.95 else "loss", f"RAM interactiva {gh['ram_sesion_adicional_mib']['interactiva']} vs 6.95 MiB"),
        chip("win", f"Arranque {gh['arranque_cli_ms']} vs 9 ms"),
        chip("loss", "bench-v1 9/10 vs opencode 10/10"),
        chip("loss", "Caché bench-v1 75.8% vs 82.4%"),
        chip("win", "Caché canario-v2 91.4% (V42)"),
        chip("win" if gh_ult and cal_v50 and gh_ult["pasan"] >= cal_v50["pasan"] else "loss", f"bench-v2 glory-harness {gh_ult['pasan']}/{gh_ult['medidas']} vs glory-harness V49 (ref. interna) {cal_v50['pasan']}/{cal_v50['medidas']} ({gh_ult_ver}, n=1)") if gh_ult and cal_v50 else "",
        chip("loss" if oc_bench and gh_ult and oc_bench["pasan"] > gh_ult["pasan"] else "win", f"bench-v2 CLI real opencode: {oc_bench['pasan']}/{oc_bench['medidas']} vs glory-harness {gh_ult['pasan']}/{gh_ult['medidas']} ({gh_ult_ver}, n=1)") if oc_bench and gh_ult else (chip("pending", f"bench-v2 CLI real opencode: {bv2['opencode_cli']['pasan']}/{bv2['opencode_cli']['medidas']} en canario-v2 (n=1)") if bv2 and bv2.get("opencode_cli") else ""),
        chip("pending", f"2.º modelo Groq {sm_ult['modelo']}: {sm_ult['pasan']}/{sm_ult['medidas']} en canario-v2 (n=1)") if sm_ult else "",
        chip("pending", f"bench-v2 --revision retirada en V61 ({bv2['revision_v57']['pasan']}/{bv2['revision_v57']['medidas']} en V57)") if bv2 and bv2.get("revision_v57") else "",
        chip("pending", f"bench-v2 V61: {bv2['autopsia_v61']['estables']} fallos estables ({bv2['autopsia_v61']['error_modelo']} modelo, {bv2['autopsia_v61']['brecha_spec']} spec)") if bv2 and bv2.get("autopsia_v61") else "",
        chip("pending", ab_balance) if ab_balance else "",
        chip_v3,
        chip("win", "jcode-bench hy4-flash: 3/3 con score positivo"),
        chip("pending", "Confianza / hill-climbability: gap"),
    ])
