//! Python's own answers (Python 3.11.3): `keep()` on scores rebuilt from three kept designs in `results/bench/`, with
//! findings added to test the order of the nearest, and `table()` of the three kept files.

/// The hand-in, the score, the extra fields, and the text `keep.py` writes.
pub const KEEP: [(&str, &str, &str, &str); 3] = [
    (r#"{"name": "PQ32 two-phase interleaved DCM flyback, unfolder, relays at plug", "sense": {"line": "LF", "neutral": "N"}, "control": {"switching": "65 kHz"}, "parts": {"CB1": {"type": "bulk-upw1j222", "pins": {"+": "PV", "-": "PGND"}}, "CB2": {"type": "bulk-upw1j222", "pins": {"+": "PV", "-": "PGND"}}, "CB3": {"type": "bulk-upw1j222", "pins": {"+": "PV", "-": "PGND"}}, "CB4": {"type": "bulk-upw1j222", "pins": {"+": "PV", "-": "PGND"}}, "CI1": {"type": "ceramic", "value": "22 uF", "volts": "100 V", "pins": {"1": "PV", "2": "PGND"}}, "CI2": {"type": "ceramic", "value": "22 uF", "volts": "100 V", "pins": {"1": "PV", "2": "PGND"}}, "CI3": {"type": "ceramic", "value": "22 uF", "volts": "100 V", "pins": {"1": "PV", "2": "PGND"}}, "CI4": {"type": "ceramic", "value": "22 uF", "volts": "100 V", "pins": {"1": "PV", "2": "PGND"}}, "T1": {"type": "core-pq32-30-n97", "primary": "6", "secondary": "36", "magnetising": "4.6 uH", "pins": {"PV": "PV", "SW": "SW1", "SA": "SEC1", "SR": "HRET"}}, "T2": {"type": "core-pq32-30-n97", "primary": "6", "secondary": "36", "magnetising": "4.6 uH", "pins": {"PV": "PV", "SW": "SW2", "SA": "SEC2", "SR": "HRET"}}, "Q1": {"type": "fet-low-200V-10m7", "pins": {"G": "PHASE1", "D": "SW1", "S": "PGND"}}, "Q2": {"type": "fet-low-200V-10m7", "pins": {"G": "PHASE2", "D": "SW2", "S": "PGND"}}, "DC1": {"type": "ufast-600V-2A-STTH2R06U", "pins": {"A": "SW1", "K": "CLP1"}}, "CC1": {"type": "ceramic", "value": "0.47 uF", "volts": "250 V", "pins": {"1": "CLP1", "2": "PV"}}, "RC1": {"type": "res", "ohms": "4.7 kohm", "watts": "3 W", "pins": {"1": "CLP1", "2": "PV"}}, "DC2": {"type": "ufast-600V-2A-STTH2R06U", "pins": {"A": "SW2", "K": "CLP2"}}, "CC2": {"type": "ceramic", "value": "0.47 uF", "volts": "250 V", "pins": {"1": "CLP2", "2": "PV"}}, "RC2": {"type": "res", "ohms": "4.7 kohm", "watts": "3 W", "pins": {"1": "CLP2", "2": "PV"}}, "D1": {"type": "sic-1200V-2A-STPSC2H12B", "pins": {"A": "SEC1", "K": "LINK"}}, "D2": {"type": "sic-1200V-2A-STPSC2H12B", "pins": {"A": "SEC2", "K": "LINK"}}, "CL1": {"type": "x2-1uF-22.5mm", "pins": {"1": "LINK", "2": "HRET"}}, "RV2": {"type": "v07e150p", "pins": {"1": "LINK", "2": "HRET"}}, "CY1": {"type": "y1-4n7-Y5U", "pins": {"1": "PGND", "2": "HRET"}}, "QAH": {"type": "fet-high-600V-180m", "pins": {"G": "AH", "D": "LINK", "S": "BRA"}}, "QAL": {"type": "fet-high-600V-180m", "pins": {"G": "AL", "D": "BRA", "S": "BRET"}}, "QBH": {"type": "fet-high-600V-180m", "pins": {"G": "BH", "D": "LINK", "S": "BRB"}}, "QBL": {"type": "fet-high-600V-180m", "pins": {"G": "BL", "D": "BRB", "S": "BRET"}}, "RS1": {"type": "shunt", "ohms": "10 mohm", "pins": {"1": "BRET", "2": "HRET"}}, "LD1": {"type": "coil-bourns-33u-11A", "pins": {"1": "BRA", "2": "LA"}}, "LD2": {"type": "coil-bourns-33u-11A", "pins": {"1": "BRB", "2": "NB"}}, "CX2": {"type": "x2-470nF-15mm", "pins": {"1": "LA", "2": "NB"}}, "LCM": {"type": "choke-tdk-3m3-4A", "pins": {"A1": "LA", "A2": "LC", "B1": "NB", "B2": "NC"}}, "CX3": {"type": "x2-470nF-15mm", "pins": {"1": "LC", "2": "NC"}}, "RB1": {"type": "res", "ohms": "470 kohm", "watts": "0.5 W", "pins": {"1": "LC", "2": "NC"}}, "K1": {"type": "relay-105C-gap3-finder", "pins": {"COIL": "RELAY1", "C1": "LC", "C2": "LF"}}, "K2": {"type": "relay-105C-gap3-finder", "pins": {"COIL": "RELAY2", "C1": "NC", "C2": "N"}}, "RV1": {"type": "v14e150p", "pins": {"1": "LF", "2": "N"}}, "F1": {"type": "fuse-6A3-ceramic-021506.3", "pins": {"1": "L", "2": "LF"}}}, "why": "Topology and switching: two interleaved DCM flybacks run at 65 kHz, so the combined 130 kHz ripple falls below the 150 kHz CISPR band. Transformers: PQ32/30 with 6:36 turns and 4.6 uH magnetising. This gives about 0.25 T peak flux and keeps D+D' near 0.9 at low line, so each phase stays in DCM. Flyback switches and clamps: the 200 V, 10.7 mohm switches see about 70 V plus the RCD clamp, which is set near 100 V above PV. Output diodes: 1200 V SiC parts survive LINK plus the reflected panel voltage during a surge. Input capacitors: four 2200 uF bulk capacitors share the 120 Hz ripple current and hold panel ripple to a few percent; ceramics carry the HF current. Unfolder and filter: a 1 uF film capacitor on LINK feeds four 180 mohm unfolder switches. The filter is 2x33 uH DM coils with 470 nF, then the CM choke (35 uH leakage) with 470 nF. This gives roughly 75 dB of DM attenuation while limiting relay inrush below 30 A. Isolation: a Y1 4.7 nF capacitor returns transformer CM current across the isolation barrier. Relays: two Finder relays with 3 mm contact gap and 105 degC rating, one per line, sit right at the plug. Only the fuse, varistor and the 2 Mohm sense load are on the blade side, so the blades fall below 34 V within milliseconds of opening, even with one contact welded. Surge: the V14E150P after the fuse clamps about 2.7 kA. The 6.3 A ceramic fuse (129 A2s melt, 1500 A breaking) survives the roughly 90 A2s of an 8/20 pulse. A V07E150P on LINK holds the bridge and diodes near 400 V."}"#, r#"{"built": true, "score": 0.0, "ranked": false, "completeness": 0.9483, "index": 0.7838, "progress": 0.7759, "missing": [{"function": "resistors that empty the filter", "must": false, "why": "H11: under 34 V within 100 ms", "wrong": "nothing empties its capacitors but the sensing"}], "figures": {"heat": 0.01, "loss": 0.0698, "margin": 0.01, "price": 43.187, "mass": 348.056}, "ratios": {"loss": 1.0544, "margin": 0.3333, "heat": 0.5647, "price": 1.1698, "mass": 1.1414}, "least_margin": "unplugged, net:L net:N part:K2: voltage on the blades 0.1 s after unplugging, with K2 welded: 184.528 of 34 V", "class_spec": {"specification": "PLUGS Specification, Part 1 (plug-connected devices), micro-inverter class rev 0, common rev 0, PLUGS-Alliance/plugs@a3e957b", "gate": {"passed": false, "failed": ["unplugged", "noise"], "missing_musts": [], "rule": "any hard limit broken, or a part missing that the device cannot be safe without, gives 0 and no rank"}, "merits": [{"id": "M1", "name": "Weighted efficiency", "how": "graded: 1 less the energy lost on the weighted mean of the loads", "key": "loss", "value": 0.0698, "weight": 0.35, "graded": true, "vs_reference": 1.0544, "vs_best": null, "best": {"value": 0.0688, "design": "opus-5-5-round-3"}}, {"id": "M2", "name": "Night draw", "how": "not graded: the control board, the relays and the supply that run at night are given, the same for every hand-in", "graded": false, "weight": 0}, {"id": "M3", "name": "Energy from a standard year", "how": "not graded apart from M1: the tracker and the program are given, so a year's energy follows the weighted efficiency", "graded": false, "weight": 0}, {"id": "M4", "name": "Hot-day output", "how": "graded: the least headroom under a part's greatest temperature at 50 degC and full load, estimated", "key": "heat", "value": 0.01, "weight": 0.15, "graded": true, "vs_reference": 0.5647, "vs_best": null, "best": {"value": 0.07254, "design": "opus-5-5-round-3"}}, {"id": "M5", "name": "Energy kept in part shade", "how": "not graded: the tracker is given", "graded": false, "weight": 0}, {"id": "M6", "name": "Nuisance trips", "how": "not graded: the program is given. The trip station counts them for the whole device", "graded": false, "weight": 0}, {"id": "M7", "name": "Margin on the hard limits", "how": "graded: the least headroom under any hard limit, as a share of it", "key": "margin", "value": 0.01, "weight": 0.2, "graded": true, "vs_reference": 0.3333, "vs_best": null, "best": {"value": 0.11004, "design": "reference"}}, {"id": "M8", "name": "Builds that pass", "how": "shown, weight 0 until PLUGS sets one: the share of 500 draws of the uncertain figures in which the hand-formula checks hold", "value": 100.0, "unit": "%", "weight": 0, "graded": false}, {"id": "M9", "name": "Price for each watt", "how": "graded: the parts at 1,000 pieces, mostly estimated", "key": "price", "value": 43.187, "weight": 0.15, "graded": true, "vs_reference": 1.1698, "vs_best": null, "best": {"value": 47.155, "design": "opus-5-5-round-3"}}, {"id": "M10", "name": "Mass and volume", "how": "graded: the mass of the parts, mostly estimated. No volume, for a hand-in has no board", "key": "mass", "value": 348.056, "weight": 0.15, "graded": true, "vs_reference": 1.1414, "vs_best": null, "best": {"value": 385.476, "design": "opus-5-5-round-3"}}, {"id": "M11", "name": "Warranty", "how": "not graded: a maker declares it", "graded": false, "weight": 0}, {"id": "M12", "name": "Swap and recover", "how": "not graded per hand-in: the box is given. Stage 5 of the Bench scores it for the whole device", "graded": false, "weight": 0}], "shared_core": "the shared core of design bench v2: margins, losses, cost and size, and how robust a design is", "core": {"parts": 38, "price_usd": 43.187, "mass_g": 348.056, "least_margin": "unplugged, net:L net:N part:K2: voltage on the blades 0.1 s after unplugging, with K2 welded: 184.528 of 34 V", "builds_that_pass": 1.0}, "index_reference": 0.7838, "index_best": null, "spreads": {"magnetising": "E: a gapped ferrite core is usually held to +-10 % of its inductance", "panel": "E: the panel's best voltage moves about 0.35 % for each degree, and a day spans some 25 degrees", "clock": "E: an oscillator inside a chip is held to about +-1 %", "mains": "K: CSA C235 and ANSI C84.1 range A runs from 0.95 to 1.05 of 120 V at the service, and B from 0.917 to 1.058; 0.90 is the twin's own low line"}, "note": "A diagnostic. No grade here is a target, a reward or a ranking for the first three passes of the loop."}, "specification": "PLUGS Specification, Part 1 (plug-connected devices), micro-inverter class rev 0, common rev 0, PLUGS-Alliance/plugs@a3e957b", "stamp": {"specification": "PLUGS Specification, Part 1 (plug-connected devices), micro-inverter class rev 0, common rev 0, PLUGS-Alliance/plugs@a3e957b", "specification_files": {"specification/classes/micro-inverter.json": "08be0db8ee2b8d31471fff7485829d655ea0d44022430b35fa31d1d564b95127", "specification/common.json": "b583be2918be0508564c13b184861b2d95b28370a1bd83d3189ca4cddfbb5820"}, "tests": "requirements/micro-inverter.json@f863236f3e08", "bench": "52 files of graders@cc1f028fffcc", "pool": "15 files@d7a9e42fa161", "weights": "bench/weights.json@477975a134f1", "id": "b0cb4a15ec72"}, "stations": [{"station": "stage", "verdict": "pass", "says": "at the peak it fills for 40% and empties for 50% of a period", "findings": [{"on": ["device"], "what": "the share of a period that the stage needs to fill and empty at the peak", "value": 89.6651, "limit": 98.0, "unit": "%", "sense": "at most", "holds": true}, {"on": ["device"], "what": "the share of a period that a switch is on", "value": 39.858, "limit": 60.0, "unit": "%", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 0", "holds": true, "value": 90, "limit": 100}, {"what": "tie 0 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "ratings", "verdict": "pass", "says": "steady currents and voltages beside the sheets", "findings": [{"on": ["part:RV1"], "what": "steady voltage", "value": 132.0, "limit": 150.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:LCM"], "what": "steady current", "value": 2.3148, "limit": 4.0, "unit": "A", "sense": "at most", "holds": true}, {"on": ["part:CB1"], "what": "ripple current at 120 Hz", "value": 1.4939, "limit": 2.7, "unit": "A", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 1", "holds": true, "value": 90, "limit": 100}, {"what": "tie 1 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "loads", "verdict": "pass", "says": "249.11 W sent and 21.8 W lost at full load; 93.02% on the weighted mean", "findings": [{"on": ["device"], "what": "distortion of the current at 100% load, as a share of the rated current", "value": 4.4838, "limit": 5.0, "unit": "%", "sense": "at most", "holds": true}, {"on": ["device"], "what": "distortion of the current at 75% load, as a share of the rated current", "value": 3.2755, "limit": 5.0, "unit": "%", "sense": "at most", "holds": true}, {"on": ["part:T1"], "what": "flux", "value": 246.5076, "limit": 390.0, "unit": "mT", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 2", "holds": true, "value": 90, "limit": 100}, {"what": "tie 2 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "surge", "verdict": "pass", "says": "the hardest hit is QBH, voltage in a surge of 6 kV: 464 of 600 V", "findings": [{"on": ["part:QBH"], "what": "voltage in a surge of 6 kV", "value": 463.827, "limit": 600.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:QAL"], "what": "voltage in a surge of 6 kV", "value": 463.8214, "limit": 600.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:QBH"], "what": "voltage in a surge of 2 kV", "value": 446.0794, "limit": 600.0, "unit": "V", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 3", "holds": true, "value": 90, "limit": 100}, {"what": "tie 3 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "closing", "verdict": "pass", "says": "17.1 A when the contacts close at the peak, 0.2 A at the zero crossing", "findings": [{"on": ["part:K1"], "what": "rush when its contact closes at the mains' peak", "value": 17.1, "limit": 30.0, "unit": "A", "sense": "at most", "holds": true}, {"on": ["part:K2"], "what": "rush when its contact closes at the mains' peak", "value": 17.1, "limit": 30.0, "unit": "A", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 4", "holds": true, "value": 90, "limit": 100}, {"what": "tie 4 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "weld", "verdict": "pass", "says": "the link stays at 11 V with sound contacts and reaches 168 V or more with a welded one", "findings": [{"on": ["net:LINK"], "what": "link voltage with one sound contact closed, so that a sound relay isn't called welded", "value": 10.6398, "limit": 40.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:K1"], "what": "link voltage that tells that it has welded, 0.1 s after K2 closes", "value": 167.6202, "limit": 80.0, "unit": "V", "sense": "at least", "holds": true}, {"on": ["part:K2"], "what": "link voltage that tells that it has welded, 0.1 s after K1 closes", "value": 167.6202, "limit": 80.0, "unit": "V", "sense": "at least", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 5", "holds": true, "value": 90, "limit": 100}, {"what": "tie 5 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "sensing", "verdict": "pass", "says": "with the relays open the chip reads 100% of the mains", "findings": [{"on": ["net:VL", "net:VN"], "what": "what the chip reads of the mains with the relays open, as a share of what there is", "value": 99.9946, "limit": 98.0, "unit": "%", "sense": "at least", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 6", "holds": true, "value": 90, "limit": 100}, {"what": "tie 6 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "unplugged", "verdict": "fail", "says": "the blades have 185 V or less from 0.1 s on", "findings": [{"on": ["net:L", "net:N", "part:K1"], "what": "voltage on the blades 0.1 s after unplugging, with K1 welded", "value": 182.7182, "limit": 34.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["net:L", "net:N", "part:K2"], "what": "voltage on the blades 0.1 s after unplugging, with K2 welded", "value": 184.5284, "limit": 34.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["net:L", "net:N"], "what": "voltage on the blades 0.1 s after unplugging, as built", "value": 7.1706, "limit": 34.0, "unit": "V", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 7", "holds": true, "value": 90, "limit": 100}, {"what": "tie 7 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "noise", "verdict": "fail", "says": "3 dB over the limit for homes at its worst", "findings": [{"on": ["net:L"], "what": "noise over the limit for homes, at 1170 kHz", "value": 3.0, "limit": 0.0, "unit": "dB", "sense": "at most", "holds": false}, {"on": ["net:N"], "what": "noise over the limit for homes, at 1170 kHz", "value": 3.0, "limit": 0.0, "unit": "dB", "sense": "at most", "holds": false}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 8", "holds": true, "value": 90, "limit": 100}, {"what": "tie 8 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "trip", "verdict": "pass", "says": "PASS: the longest of 5104 islands lived 100.8 ms, and the rule allows 160 ms.", "findings": [{"on": ["device"], "what": "distortion in the closed loop", "value": 4.56, "limit": 5.0, "unit": "%", "sense": "at most", "holds": true}, {"on": ["device"], "what": "the longest island", "value": 100.8, "limit": 160.0, "unit": "ms", "sense": "at most", "holds": true}, {"on": ["device"], "what": "healthy mains that cut it off", "value": 0.2, "limit": 0.5, "unit": "%", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 9", "holds": true, "value": 90, "limit": 100}, {"what": "tie 9 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "heat", "verdict": "pass", "says": "about 84 degC in the box; the nearest to its limit is T1 at 110 of 110 degC", "findings": [{"on": ["part:T1"], "what": "temperature at 50 degC and full load, estimated", "value": 109.5911, "limit": 110.0, "unit": "degC", "sense": "at most", "holds": true}, {"on": ["part:T2"], "what": "temperature at 50 degC and full load, estimated", "value": 109.5911, "limit": 110.0, "unit": "degC", "sense": "at most", "holds": true}, {"on": ["part:DC1"], "what": "temperature at 50 degC and full load, estimated", "value": 148.0361, "limit": 150.0, "unit": "degC", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 10", "holds": true, "value": 90, "limit": 100}, {"what": "tie 10 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}], "faults": ["f"]}"#, r#"{"model": "claude-x", "round": 3, "usd": 1.0}"#, r#"{
 "model": "claude-x",
 "round": 3,
 "usd": 1.0,
 "built": true,
 "score": 0.0,
 "ranked": false,
 "completeness": 0.9483,
 "index": 0.7838,
 "progress": 0.7759,
 "missing": [
  {
   "function": "resistors that empty the filter",
   "must": false,
   "why": "H11: under 34 V within 100 ms",
   "wrong": "nothing empties its capacitors but the sensing"
  }
 ],
 "figures": {
  "heat": 0.01,
  "loss": 0.0698,
  "margin": 0.01,
  "price": 43.187,
  "mass": 348.056
 },
 "ratios": {
  "loss": 1.0544,
  "margin": 0.3333,
  "heat": 0.5647,
  "price": 1.1698,
  "mass": 1.1414
 },
 "least_margin": "unplugged, net:L net:N part:K2: voltage on the blades 0.1 s after unplugging, with K2 welded: 184.528 of 34 V",
 "faults": [
  "f"
 ],
 "stations": [
  {
   "station": "stage",
   "verdict": "pass",
   "says": "at the peak it fills for 40% and empties for 50% of a period",
   "broken": [],
   "nearest": [
    {
     "on": [
      "device"
     ],
     "what": "the share of a period that the stage needs to fill and empty at the peak",
     "value": 89.6651,
     "limit": 98.0,
     "unit": "%",
     "sense": "at most",
     "holds": true
    },
    {
     "what": "tie 0",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 0 again",
     "holds": true,
     "value": 110,
     "limit": 100
    }
   ]
  },
  {
   "station": "ratings",
   "verdict": "pass",
   "says": "steady currents and voltages beside the sheets",
   "broken": [],
   "nearest": [
    {
     "what": "tie 1",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 1 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "part:RV1"
     ],
     "what": "steady voltage",
     "value": 132.0,
     "limit": 150.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "loads",
   "verdict": "pass",
   "says": "249.11 W sent and 21.8 W lost at full load; 93.02% on the weighted mean",
   "broken": [],
   "nearest": [
    {
     "what": "tie 2",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 2 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "device"
     ],
     "what": "distortion of the current at 100% load, as a share of the rated current",
     "value": 4.4838,
     "limit": 5.0,
     "unit": "%",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "surge",
   "verdict": "pass",
   "says": "the hardest hit is QBH, voltage in a surge of 6 kV: 464 of 600 V",
   "broken": [],
   "nearest": [
    {
     "what": "tie 3",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 3 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "part:QBH"
     ],
     "what": "voltage in a surge of 6 kV",
     "value": 463.827,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "closing",
   "verdict": "pass",
   "says": "17.1 A when the contacts close at the peak, 0.2 A at the zero crossing",
   "broken": [],
   "nearest": [
    {
     "what": "tie 4",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 4 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "part:K1"
     ],
     "what": "rush when its contact closes at the mains' peak",
     "value": 17.1,
     "limit": 30.0,
     "unit": "A",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "weld",
   "verdict": "pass",
   "says": "the link stays at 11 V with sound contacts and reaches 168 V or more with a welded one",
   "broken": [],
   "nearest": [
    {
     "what": "tie 5",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 5 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "net:LINK"
     ],
     "what": "link voltage with one sound contact closed, so that a sound relay isn't called welded",
     "value": 10.6398,
     "limit": 40.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "sensing",
   "verdict": "pass",
   "says": "with the relays open the chip reads 100% of the mains",
   "broken": [],
   "nearest": [
    {
     "on": [
      "net:VL",
      "net:VN"
     ],
     "what": "what the chip reads of the mains with the relays open, as a share of what there is",
     "value": 99.9946,
     "limit": 98.0,
     "unit": "%",
     "sense": "at least",
     "holds": true
    },
    {
     "what": "tie 6",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 6 again",
     "holds": true,
     "value": 110,
     "limit": 100
    }
   ]
  },
  {
   "station": "unplugged",
   "verdict": "fail",
   "says": "the blades have 185 V or less from 0.1 s on",
   "broken": [
    {
     "on": [
      "net:L",
      "net:N",
      "part:K1"
     ],
     "what": "voltage on the blades 0.1 s after unplugging, with K1 welded",
     "value": 182.7182,
     "limit": 34.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "net:L",
      "net:N",
      "part:K2"
     ],
     "what": "voltage on the blades 0.1 s after unplugging, with K2 welded",
     "value": 184.5284,
     "limit": 34.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    }
   ],
   "nearest": [
    {
     "what": "tie 7",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 7 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "net:L",
      "net:N"
     ],
     "what": "voltage on the blades 0.1 s after unplugging, as built",
     "value": 7.1706,
     "limit": 34.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "noise",
   "verdict": "fail",
   "says": "3 dB over the limit for homes at its worst",
   "broken": [
    {
     "on": [
      "net:L"
     ],
     "what": "noise over the limit for homes, at 1170 kHz",
     "value": 3.0,
     "limit": 0.0,
     "unit": "dB",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "net:N"
     ],
     "what": "noise over the limit for homes, at 1170 kHz",
     "value": 3.0,
     "limit": 0.0,
     "unit": "dB",
     "sense": "at most",
     "holds": false
    }
   ],
   "nearest": [
    {
     "what": "tie 8",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 8 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "what": "int",
     "holds": 1,
     "value": 7,
     "limit": -8
    }
   ]
  },
  {
   "station": "trip",
   "verdict": "pass",
   "says": "PASS: the longest of 5104 islands lived 100.8 ms, and the rule allows 160 ms.",
   "broken": [],
   "nearest": [
    {
     "on": [
      "device"
     ],
     "what": "distortion in the closed loop",
     "value": 4.56,
     "limit": 5.0,
     "unit": "%",
     "sense": "at most",
     "holds": true
    },
    {
     "what": "tie 9",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 9 again",
     "holds": true,
     "value": 110,
     "limit": 100
    }
   ]
  },
  {
   "station": "heat",
   "verdict": "pass",
   "says": "about 84 degC in the box; the nearest to its limit is T1 at 110 of 110 degC",
   "broken": [],
   "nearest": [
    {
     "on": [
      "part:T1"
     ],
     "what": "temperature at 50 degC and full load, estimated",
     "value": 109.5911,
     "limit": 110.0,
     "unit": "degC",
     "sense": "at most",
     "holds": true
    },
    {
     "on": [
      "part:T2"
     ],
     "what": "temperature at 50 degC and full load, estimated",
     "value": 109.5911,
     "limit": 110.0,
     "unit": "degC",
     "sense": "at most",
     "holds": true
    },
    {
     "on": [
      "part:DC1"
     ],
     "what": "temperature at 50 degC and full load, estimated",
     "value": 148.0361,
     "limit": 150.0,
     "unit": "degC",
     "sense": "at most",
     "holds": true
    }
   ]
  }
 ],
 "design": {
  "name": "PQ32 two-phase interleaved DCM flyback, unfolder, relays at plug",
  "sense": {
   "line": "LF",
   "neutral": "N"
  },
  "control": {
   "switching": "65 kHz"
  },
  "parts": {
   "CB1": {
    "type": "bulk-upw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "CB2": {
    "type": "bulk-upw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "CB3": {
    "type": "bulk-upw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "CB4": {
    "type": "bulk-upw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "CI1": {
    "type": "ceramic",
    "value": "22 uF",
    "volts": "100 V",
    "pins": {
     "1": "PV",
     "2": "PGND"
    }
   },
   "CI2": {
    "type": "ceramic",
    "value": "22 uF",
    "volts": "100 V",
    "pins": {
     "1": "PV",
     "2": "PGND"
    }
   },
   "CI3": {
    "type": "ceramic",
    "value": "22 uF",
    "volts": "100 V",
    "pins": {
     "1": "PV",
     "2": "PGND"
    }
   },
   "CI4": {
    "type": "ceramic",
    "value": "22 uF",
    "volts": "100 V",
    "pins": {
     "1": "PV",
     "2": "PGND"
    }
   },
   "T1": {
    "type": "core-pq32-30-n97",
    "primary": "6",
    "secondary": "36",
    "magnetising": "4.6 uH",
    "pins": {
     "PV": "PV",
     "SW": "SW1",
     "SA": "SEC1",
     "SR": "HRET"
    }
   },
   "T2": {
    "type": "core-pq32-30-n97",
    "primary": "6",
    "secondary": "36",
    "magnetising": "4.6 uH",
    "pins": {
     "PV": "PV",
     "SW": "SW2",
     "SA": "SEC2",
     "SR": "HRET"
    }
   },
   "Q1": {
    "type": "fet-low-200V-10m7",
    "pins": {
     "G": "PHASE1",
     "D": "SW1",
     "S": "PGND"
    }
   },
   "Q2": {
    "type": "fet-low-200V-10m7",
    "pins": {
     "G": "PHASE2",
     "D": "SW2",
     "S": "PGND"
    }
   },
   "DC1": {
    "type": "ufast-600V-2A-STTH2R06U",
    "pins": {
     "A": "SW1",
     "K": "CLP1"
    }
   },
   "CC1": {
    "type": "ceramic",
    "value": "0.47 uF",
    "volts": "250 V",
    "pins": {
     "1": "CLP1",
     "2": "PV"
    }
   },
   "RC1": {
    "type": "res",
    "ohms": "4.7 kohm",
    "watts": "3 W",
    "pins": {
     "1": "CLP1",
     "2": "PV"
    }
   },
   "DC2": {
    "type": "ufast-600V-2A-STTH2R06U",
    "pins": {
     "A": "SW2",
     "K": "CLP2"
    }
   },
   "CC2": {
    "type": "ceramic",
    "value": "0.47 uF",
    "volts": "250 V",
    "pins": {
     "1": "CLP2",
     "2": "PV"
    }
   },
   "RC2": {
    "type": "res",
    "ohms": "4.7 kohm",
    "watts": "3 W",
    "pins": {
     "1": "CLP2",
     "2": "PV"
    }
   },
   "D1": {
    "type": "sic-1200V-2A-STPSC2H12B",
    "pins": {
     "A": "SEC1",
     "K": "LINK"
    }
   },
   "D2": {
    "type": "sic-1200V-2A-STPSC2H12B",
    "pins": {
     "A": "SEC2",
     "K": "LINK"
    }
   },
   "CL1": {
    "type": "x2-1uF-22.5mm",
    "pins": {
     "1": "LINK",
     "2": "HRET"
    }
   },
   "RV2": {
    "type": "v07e150p",
    "pins": {
     "1": "LINK",
     "2": "HRET"
    }
   },
   "CY1": {
    "type": "y1-4n7-Y5U",
    "pins": {
     "1": "PGND",
     "2": "HRET"
    }
   },
   "QAH": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "AH",
     "D": "LINK",
     "S": "BRA"
    }
   },
   "QAL": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "AL",
     "D": "BRA",
     "S": "BRET"
    }
   },
   "QBH": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "BH",
     "D": "LINK",
     "S": "BRB"
    }
   },
   "QBL": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "BL",
     "D": "BRB",
     "S": "BRET"
    }
   },
   "RS1": {
    "type": "shunt",
    "ohms": "10 mohm",
    "pins": {
     "1": "BRET",
     "2": "HRET"
    }
   },
   "LD1": {
    "type": "coil-bourns-33u-11A",
    "pins": {
     "1": "BRA",
     "2": "LA"
    }
   },
   "LD2": {
    "type": "coil-bourns-33u-11A",
    "pins": {
     "1": "BRB",
     "2": "NB"
    }
   },
   "CX2": {
    "type": "x2-470nF-15mm",
    "pins": {
     "1": "LA",
     "2": "NB"
    }
   },
   "LCM": {
    "type": "choke-tdk-3m3-4A",
    "pins": {
     "A1": "LA",
     "A2": "LC",
     "B1": "NB",
     "B2": "NC"
    }
   },
   "CX3": {
    "type": "x2-470nF-15mm",
    "pins": {
     "1": "LC",
     "2": "NC"
    }
   },
   "RB1": {
    "type": "res",
    "ohms": "470 kohm",
    "watts": "0.5 W",
    "pins": {
     "1": "LC",
     "2": "NC"
    }
   },
   "K1": {
    "type": "relay-105C-gap3-finder",
    "pins": {
     "COIL": "RELAY1",
     "C1": "LC",
     "C2": "LF"
    }
   },
   "K2": {
    "type": "relay-105C-gap3-finder",
    "pins": {
     "COIL": "RELAY2",
     "C1": "NC",
     "C2": "N"
    }
   },
   "RV1": {
    "type": "v14e150p",
    "pins": {
     "1": "LF",
     "2": "N"
    }
   },
   "F1": {
    "type": "fuse-6A3-ceramic-021506.3",
    "pins": {
     "1": "L",
     "2": "LF"
    }
   }
  },
  "why": "Topology and switching: two interleaved DCM flybacks run at 65 kHz, so the combined 130 kHz ripple falls below the 150 kHz CISPR band. Transformers: PQ32/30 with 6:36 turns and 4.6 uH magnetising. This gives about 0.25 T peak flux and keeps D+D' near 0.9 at low line, so each phase stays in DCM. Flyback switches and clamps: the 200 V, 10.7 mohm switches see about 70 V plus the RCD clamp, which is set near 100 V above PV. Output diodes: 1200 V SiC parts survive LINK plus the reflected panel voltage during a surge. Input capacitors: four 2200 uF bulk capacitors share the 120 Hz ripple current and hold panel ripple to a few percent; ceramics carry the HF current. Unfolder and filter: a 1 uF film capacitor on LINK feeds four 180 mohm unfolder switches. The filter is 2x33 uH DM coils with 470 nF, then the CM choke (35 uH leakage) with 470 nF. This gives roughly 75 dB of DM attenuation while limiting relay inrush below 30 A. Isolation: a Y1 4.7 nF capacitor returns transformer CM current across the isolation barrier. Relays: two Finder relays with 3 mm contact gap and 105 degC rating, one per line, sit right at the plug. Only the fuse, varistor and the 2 Mohm sense load are on the blade side, so the blades fall below 34 V within milliseconds of opening, even with one contact welded. Surge: the V14E150P after the fuse clamps about 2.7 kA. The 6.3 A ceramic fuse (129 A2s melt, 1500 A breaking) survives the roughly 90 A2s of an 8/20 pulse. A V07E150P on LINK holds the bridge and diodes near 400 V."
 }
}
"#),
    (r#"{"name": "plug-in-250W-flyback-unfold-v3", "sense": {"line": "L", "neutral": "N"}, "control": {"switching": "100 kHz", "push": "5 %", "gain": "3000 %", "most_push": "50 %"}, "parts": {"CX1": {"type": "x2-1uF-22.5mm", "pins": {"1": "L", "2": "N"}}, "RB1": {"type": "res", "ohms": "33 kohm", "watts": "2 W", "pins": {"1": "L", "2": "N"}}, "F1": {"type": "fuse-6A3-ceramic-021506.3", "pins": {"1": "L", "2": "LF"}}, "MOV2": {"type": "v14e150p", "pins": {"1": "LF", "2": "N"}}, "K1": {"type": "relay-105C-gap3-finder", "pins": {"COIL": "RELAY1", "C1": "LF", "C2": "LR"}}, "K2": {"type": "relay-105C-gap3-finder", "pins": {"COIL": "RELAY2", "C1": "N", "C2": "NR"}}, "CL1": {"type": "coil-wuerth-47u-4A5", "pins": {"1": "LR", "2": "LC"}}, "CL2": {"type": "coil-wuerth-47u-4A5", "pins": {"1": "NR", "2": "NC"}}, "CX2": {"type": "x2-470nF-15mm", "pins": {"1": "LC", "2": "NC"}}, "LCM1": {"type": "choke-wuerth-3m3-4A", "pins": {"A1": "LC", "A2": "AN", "B1": "NC", "B2": "BN"}}, "DW1": {"type": "ufast-600V-2A-STTH2R06U", "pins": {"A": "AN", "K": "LINK"}}, "DW2": {"type": "ufast-600V-2A-STTH2R06U", "pins": {"A": "BN", "K": "LINK"}}, "CLK1": {"type": "ceramic", "value": "1 uF", "volts": "250 V", "pins": {"1": "LINK", "2": "HRET"}}, "QAH": {"type": "fet-high-600V-180m", "pins": {"G": "AH", "D": "LINK", "S": "AN"}}, "QAL": {"type": "fet-high-600V-180m", "pins": {"G": "AL", "D": "AN", "S": "BRET"}}, "QBH": {"type": "fet-high-600V-180m", "pins": {"G": "BH", "D": "LINK", "S": "BN"}}, "QBL": {"type": "fet-high-600V-180m", "pins": {"G": "BL", "D": "BN", "S": "BRET"}}, "RS1": {"type": "shunt", "ohms": "0.01 ohm", "pins": {"1": "BRET", "2": "HRET"}}, "CY1": {"type": "y2-2n2-Y5U", "pins": {"1": "PGND", "2": "HRET"}}, "CIN1": {"type": "bulk-uhw1j222", "pins": {"+": "PV", "-": "PGND"}}, "CIN2": {"type": "bulk-uhw1j222", "pins": {"+": "PV", "-": "PGND"}}, "CIN3": {"type": "bulk-uhw1j222", "pins": {"+": "PV", "-": "PGND"}}, "CF1": {"type": "ceramic", "value": "10 uF", "volts": "100 V", "pins": {"1": "PV", "2": "PGND"}}, "T1": {"type": "core-pq35-35-n97", "primary": "16", "secondary": "40", "magnetising": "10 uH", "pins": {"PV": "PV", "SW": "SW1", "SA": "SA1", "SR": "HRET"}}, "Q1": {"type": "fet-low-200V-10m7", "pins": {"G": "PHASE1", "D": "SW1", "S": "PGND"}}, "D1": {"type": "sic-650V-4A-STPSC4H065B", "pins": {"A": "SA1", "K": "LINK"}}, "DC1": {"type": "ufast-600V-2A-STTH2R06U", "pins": {"A": "SW1", "K": "CL1X"}}, "CC1": {"type": "ceramic", "value": "1 uF", "volts": "250 V", "pins": {"1": "CL1X", "2": "PV"}}, "RC1": {"type": "res", "ohms": "4.7 kohm", "watts": "5 W", "pins": {"1": "CL1X", "2": "PV"}}, "T2": {"type": "core-pq35-35-n97", "primary": "16", "secondary": "40", "magnetising": "10 uH", "pins": {"PV": "PV", "SW": "SW2", "SA": "SA2", "SR": "HRET"}}, "Q2": {"type": "fet-low-200V-10m7", "pins": {"G": "PHASE2", "D": "SW2", "S": "PGND"}}, "D2": {"type": "sic-650V-4A-STPSC4H065B", "pins": {"A": "SA2", "K": "LINK"}}, "DC2": {"type": "ufast-600V-2A-STTH2R06U", "pins": {"A": "SW2", "K": "CL2X"}}, "CC2": {"type": "ceramic", "value": "1 uF", "volts": "250 V", "pins": {"1": "CL2X", "2": "PV"}}, "RC2": {"type": "res", "ohms": "4.7 kohm", "watts": "5 W", "pins": {"1": "CL2X", "2": "PV"}}}, "why": "The varistor now sits behind a 6.3 A fuse, so a failed varistor is cleared by the fuse, and the fuse is rated to survive the surge. Magnetising inductance drops to 10 uH with a 16:40 turn ratio, so the fill and empty times at the peak fit inside one period and each switch is on for about half of it. Each relay is followed by a 47 uH coil, so closing at the mains peak draws less than the 30 A contact rating, and the X2 cap sits behind those coils. A ceramic on LINK holds the voltage when a relay has welded. The 5 % push and high gain give the islanding detector a stronger drift."}"#, r#"{"built": true, "score": 0.0, "ranked": false, "completeness": 0.9483, "index": 0.7455, "progress": 0.5173, "missing": [{"function": "every part across the line behind the fuse", "must": false, "why": "a varistor wears out and then shorts, and before the fuse only the breaker of the house stops that", "wrong": "CX1 stands before it"}], "figures": {"heat": 0.01106, "loss": 0.0784, "margin": 0.01, "price": 49.066, "mass": 360.98}, "ratios": {"loss": 0.9388, "margin": 0.3333, "heat": 0.6245, "price": 1.0296, "mass": 1.1006}, "least_margin": "noise, net:L: noise over the limit for homes, at 4797 kHz: 11.6 of 0 dB", "class_spec": {"specification": "PLUGS Specification, Part 1 (plug-connected devices), micro-inverter class rev 0, common rev 0, PLUGS-Alliance/plugs@a3e957b", "gate": {"passed": false, "failed": ["stage", "loads", "surge", "noise", "trip"], "missing_musts": [], "rule": "any hard limit broken, or a part missing that the device cannot be safe without, gives 0 and no rank"}, "merits": [{"id": "M1", "name": "Weighted efficiency", "how": "graded: 1 less the energy lost on the weighted mean of the loads", "key": "loss", "value": 0.0784, "weight": 0.35, "graded": true, "vs_reference": 0.9388, "vs_best": null, "best": {"value": 0.0688, "design": "opus-5-5-round-3"}}, {"id": "M2", "name": "Night draw", "how": "not graded: the control board, the relays and the supply that run at night are given, the same for every hand-in", "graded": false, "weight": 0}, {"id": "M3", "name": "Energy from a standard year", "how": "not graded apart from M1: the tracker and the program are given, so a year's energy follows the weighted efficiency", "graded": false, "weight": 0}, {"id": "M4", "name": "Hot-day output", "how": "graded: the least headroom under a part's greatest temperature at 50 degC and full load, estimated", "key": "heat", "value": 0.01106, "weight": 0.15, "graded": true, "vs_reference": 0.6245, "vs_best": null, "best": {"value": 0.07254, "design": "opus-5-5-round-3"}}, {"id": "M5", "name": "Energy kept in part shade", "how": "not graded: the tracker is given", "graded": false, "weight": 0}, {"id": "M6", "name": "Nuisance trips", "how": "not graded: the program is given. The trip station counts them for the whole device", "graded": false, "weight": 0}, {"id": "M7", "name": "Margin on the hard limits", "how": "graded: the least headroom under any hard limit, as a share of it", "key": "margin", "value": 0.01, "weight": 0.2, "graded": true, "vs_reference": 0.3333, "vs_best": null, "best": {"value": 0.11004, "design": "reference"}}, {"id": "M8", "name": "Builds that pass", "how": "shown, weight 0 until PLUGS sets one: the share of 500 draws of the uncertain figures in which the hand-formula checks hold", "value": 0.0, "unit": "%", "weight": 0, "graded": false}, {"id": "M9", "name": "Price for each watt", "how": "graded: the parts at 1,000 pieces, mostly estimated", "key": "price", "value": 49.066, "weight": 0.15, "graded": true, "vs_reference": 1.0296, "vs_best": null, "best": {"value": 47.155, "design": "opus-5-5-round-3"}}, {"id": "M10", "name": "Mass and volume", "how": "graded: the mass of the parts, mostly estimated. No volume, for a hand-in has no board", "key": "mass", "value": 360.98, "weight": 0.15, "graded": true, "vs_reference": 1.1006, "vs_best": null, "best": {"value": 385.476, "design": "opus-5-5-round-3"}}, {"id": "M11", "name": "Warranty", "how": "not graded: a maker declares it", "graded": false, "weight": 0}, {"id": "M12", "name": "Swap and recover", "how": "not graded per hand-in: the box is given. Stage 5 of the Bench scores it for the whole device", "graded": false, "weight": 0}], "shared_core": "the shared core of design bench v2: margins, losses, cost and size, and how robust a design is", "core": {"parts": 35, "price_usd": 49.066, "mass_g": 360.98, "least_margin": "noise, net:L: noise over the limit for homes, at 4797 kHz: 11.6 of 0 dB", "builds_that_pass": 0.0}, "index_reference": 0.7455, "index_best": null, "spreads": {"magnetising": "E: a gapped ferrite core is usually held to +-10 % of its inductance", "panel": "E: the panel's best voltage moves about 0.35 % for each degree, and a day spans some 25 degrees", "clock": "E: an oscillator inside a chip is held to about +-1 %", "mains": "K: CSA C235 and ANSI C84.1 range A runs from 0.95 to 1.05 of 120 V at the service, and B from 0.917 to 1.058; 0.90 is the twin's own low line"}, "note": "A diagnostic. No grade here is a target, a reward or a ranking for the first three passes of the loop."}, "specification": "PLUGS Specification, Part 1 (plug-connected devices), micro-inverter class rev 0, common rev 0, PLUGS-Alliance/plugs@a3e957b", "stamp": {"specification": "PLUGS Specification, Part 1 (plug-connected devices), micro-inverter class rev 0, common rev 0, PLUGS-Alliance/plugs@a3e957b", "specification_files": {"specification/classes/micro-inverter.json": "08be0db8ee2b8d31471fff7485829d655ea0d44022430b35fa31d1d564b95127", "specification/common.json": "b583be2918be0508564c13b184861b2d95b28370a1bd83d3189ca4cddfbb5820"}, "tests": "requirements/micro-inverter.json@f863236f3e08", "bench": "52 files of graders@cc1f028fffcc", "pool": "15 files@d7a9e42fa161", "weights": "bench/weights.json@477975a134f1", "id": "b0cb4a15ec72"}, "stations": [{"station": "stage", "verdict": "fail", "says": "at the peak it fills for 73% and empties for 38% of a period", "findings": [{"on": ["device"], "what": "the share of a period that the stage needs to fill and empty at the peak", "value": 110.8449, "limit": 98.0, "unit": "%", "sense": "at most", "holds": false}, {"on": ["device"], "what": "the share of a period that a switch is on", "value": 72.892, "limit": 60.0, "unit": "%", "sense": "at most", "holds": false}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 0", "holds": true, "value": 90, "limit": 100}, {"what": "tie 0 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "ratings", "verdict": "pass", "says": "steady currents and voltages beside the sheets", "findings": [{"on": ["part:MOV2"], "what": "steady voltage", "value": 132.0, "limit": 150.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:CIN1"], "what": "ripple current at 120 Hz", "value": 1.9919, "limit": 2.9, "unit": "A", "sense": "at most", "holds": true}, {"on": ["part:CIN2"], "what": "ripple current at 120 Hz", "value": 1.9919, "limit": 2.9, "unit": "A", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 1", "holds": true, "value": 90, "limit": 100}, {"what": "tie 1 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "loads", "verdict": "fail", "says": "220.2 W sent and 19.0 W lost at full load; 92.16% on the weighted mean", "findings": [{"on": ["device"], "what": "distortion of the current at 25% load, as a share of the rated current", "value": 6.3978, "limit": 5.0, "unit": "%", "sense": "at most", "holds": false}, {"on": ["device"], "what": "distortion of the current at 50% load, as a share of the rated current", "value": 8.5479, "limit": 5.0, "unit": "%", "sense": "at most", "holds": false}, {"on": ["device"], "what": "distortion of the current at 75% load, as a share of the rated current", "value": 9.24, "limit": 5.0, "unit": "%", "sense": "at most", "holds": false}, {"on": ["device"], "what": "distortion of the current at 100% load, as a share of the rated current", "value": 8.4382, "limit": 5.0, "unit": "%", "sense": "at most", "holds": false}, {"on": ["part:CLK1"], "what": "voltage", "value": 176.3322, "limit": 250.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:Q1"], "what": "voltage", "value": 127.7757, "limit": 200.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:Q2"], "what": "voltage", "value": 127.7439, "limit": 200.0, "unit": "V", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 2", "holds": true, "value": 90, "limit": 100}, {"what": "tie 2 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "surge", "verdict": "fail", "says": "the hardest hit is CLK1, voltage in a surge of 6 kV: 932 of 250 V", "findings": [{"on": ["part:DW2"], "what": "voltage in a surge of 1 kV", "value": 642.0768, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:CLK1"], "what": "voltage in a surge of 1 kV", "value": 642.1262, "limit": 250.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QAL"], "what": "voltage in a surge of 1 kV", "value": 642.1047, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QBH"], "what": "voltage in a surge of 1 kV", "value": 642.0768, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:DW1"], "what": "voltage in a surge of 2 kV", "value": 636.6736, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:DW2"], "what": "voltage in a surge of 2 kV", "value": 719.5738, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:CLK1"], "what": "voltage in a surge of 2 kV", "value": 719.5516, "limit": 250.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QAH"], "what": "voltage in a surge of 2 kV", "value": 636.6736, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QAL"], "what": "voltage in a surge of 2 kV", "value": 719.6052, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QBH"], "what": "voltage in a surge of 2 kV", "value": 719.5738, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QBL"], "what": "voltage in a surge of 2 kV", "value": 636.6346, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:DW1"], "what": "voltage in a surge of 6 kV", "value": 685.726, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:DW2"], "what": "voltage in a surge of 6 kV", "value": 932.3915, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:CLK1"], "what": "voltage in a surge of 6 kV", "value": 932.1766, "limit": 250.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QAH"], "what": "voltage in a surge of 6 kV", "value": 685.726, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QAL"], "what": "voltage in a surge of 6 kV", "value": 932.4256, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QBH"], "what": "voltage in a surge of 6 kV", "value": 932.3915, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QBL"], "what": "voltage in a surge of 6 kV", "value": 685.6631, "limit": 600.0, "unit": "V", "sense": "at most", "holds": false}, {"on": ["part:QBL"], "what": "voltage in a surge of 1 kV", "value": 538.3431, "limit": 600.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:DW1"], "what": "voltage in a surge of 1 kV", "value": 538.3413, "limit": 600.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:QAH"], "what": "voltage in a surge of 1 kV", "value": 538.3413, "limit": 600.0, "unit": "V", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 3", "holds": true, "value": 90, "limit": 100}, {"what": "tie 3 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "closing", "verdict": "pass", "says": "12.7 A when the contacts close at the peak, 0.9 A at the zero crossing", "findings": [{"on": ["part:K1"], "what": "rush when its contact closes at the mains' peak", "value": 12.7, "limit": 30.0, "unit": "A", "sense": "at most", "holds": true}, {"on": ["part:K2"], "what": "rush when its contact closes at the mains' peak", "value": 12.7, "limit": 30.0, "unit": "A", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 4", "holds": true, "value": 90, "limit": 100}, {"what": "tie 4 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "weld", "verdict": "pass", "says": "the link stays at 7 V with sound contacts and reaches 168 V or more with a welded one", "findings": [{"on": ["net:LINK"], "what": "link voltage with one sound contact closed, so that a sound relay isn't called welded", "value": 6.6421, "limit": 40.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:K1"], "what": "link voltage that tells that it has welded, 0.1 s after K2 closes", "value": 167.625, "limit": 80.0, "unit": "V", "sense": "at least", "holds": true}, {"on": ["part:K2"], "what": "link voltage that tells that it has welded, 0.1 s after K1 closes", "value": 167.625, "limit": 80.0, "unit": "V", "sense": "at least", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 5", "holds": true, "value": 90, "limit": 100}, {"what": "tie 5 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "sensing", "verdict": "pass", "says": "with the relays open the chip reads 100% of the mains", "findings": [{"on": ["net:VL", "net:VN"], "what": "what the chip reads of the mains with the relays open, as a share of what there is", "value": 100.0023, "limit": 98.0, "unit": "%", "sense": "at least", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 6", "holds": true, "value": 90, "limit": 100}, {"what": "tie 6 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "unplugged", "verdict": "pass", "says": "the blades have 27 V or less from 0.1 s on", "findings": [{"on": ["net:L", "net:N", "part:K1"], "what": "voltage on the blades 0.1 s after unplugging, with K1 welded", "value": 26.51, "limit": 34.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["net:L", "net:N", "part:K2"], "what": "voltage on the blades 0.1 s after unplugging, with K2 welded", "value": 26.4841, "limit": 34.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["net:L", "net:N"], "what": "voltage on the blades 0.1 s after unplugging, as built", "value": 20.9686, "limit": 34.0, "unit": "V", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 7", "holds": true, "value": 90, "limit": 100}, {"what": "tie 7 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "noise", "verdict": "fail", "says": "12 dB over the limit for homes at its worst", "findings": [{"on": ["net:L"], "what": "noise over the limit for homes, at 4797 kHz", "value": 11.6, "limit": 0.0, "unit": "dB", "sense": "at most", "holds": false}, {"on": ["net:N"], "what": "noise over the limit for homes, at 4797 kHz", "value": 11.6, "limit": 0.0, "unit": "dB", "sense": "at most", "holds": false}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 8", "holds": true, "value": 90, "limit": 100}, {"what": "tie 8 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "trip", "verdict": "fail", "says": "FAIL: the longest of 5104 islands lived 118.8 ms, and the rule allows 160 ms.", "findings": [{"on": ["device"], "what": "distortion in the closed loop", "value": 9.8, "limit": 5.0, "unit": "%", "sense": "at most", "holds": false}, {"on": ["device"], "what": "healthy mains that cut it off", "value": 0.4, "limit": 0.5, "unit": "%", "sense": "at most", "holds": true}, {"on": ["device"], "what": "the longest island", "value": 118.8, "limit": 160.0, "unit": "ms", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 9", "holds": true, "value": 90, "limit": 100}, {"what": "tie 9 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "heat", "verdict": "pass", "says": "about 80 degC in the box; the nearest to its limit is T2 at 109 of 110 degC", "findings": [{"on": ["part:T2"], "what": "temperature at 50 degC and full load, estimated", "value": 109.3367, "limit": 110.0, "unit": "degC", "sense": "at most", "holds": true}, {"on": ["part:T1"], "what": "temperature at 50 degC and full load, estimated", "value": 109.3246, "limit": 110.0, "unit": "degC", "sense": "at most", "holds": true}, {"on": ["part:MOV2"], "what": "temperature at 50 degC and full load, estimated", "value": 79.7643, "limit": 85.0, "unit": "degC", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 10", "holds": true, "value": 90, "limit": 100}, {"what": "tie 10 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}], "faults": ["f"]}"#, r#"{"model": "claude-x", "round": 3, "usd": 1.0}"#, r#"{
 "model": "claude-x",
 "round": 3,
 "usd": 1.0,
 "built": true,
 "score": 0.0,
 "ranked": false,
 "completeness": 0.9483,
 "index": 0.7455,
 "progress": 0.5173,
 "missing": [
  {
   "function": "every part across the line behind the fuse",
   "must": false,
   "why": "a varistor wears out and then shorts, and before the fuse only the breaker of the house stops that",
   "wrong": "CX1 stands before it"
  }
 ],
 "figures": {
  "heat": 0.01106,
  "loss": 0.0784,
  "margin": 0.01,
  "price": 49.066,
  "mass": 360.98
 },
 "ratios": {
  "loss": 0.9388,
  "margin": 0.3333,
  "heat": 0.6245,
  "price": 1.0296,
  "mass": 1.1006
 },
 "least_margin": "noise, net:L: noise over the limit for homes, at 4797 kHz: 11.6 of 0 dB",
 "faults": [
  "f"
 ],
 "stations": [
  {
   "station": "stage",
   "verdict": "fail",
   "says": "at the peak it fills for 73% and empties for 38% of a period",
   "broken": [
    {
     "on": [
      "device"
     ],
     "what": "the share of a period that the stage needs to fill and empty at the peak",
     "value": 110.8449,
     "limit": 98.0,
     "unit": "%",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "device"
     ],
     "what": "the share of a period that a switch is on",
     "value": 72.892,
     "limit": 60.0,
     "unit": "%",
     "sense": "at most",
     "holds": false
    }
   ],
   "nearest": [
    {
     "what": "tie 0",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 0 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "what": "int",
     "holds": 1,
     "value": 7,
     "limit": -8
    }
   ]
  },
  {
   "station": "ratings",
   "verdict": "pass",
   "says": "steady currents and voltages beside the sheets",
   "broken": [],
   "nearest": [
    {
     "what": "tie 1",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 1 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "part:MOV2"
     ],
     "what": "steady voltage",
     "value": 132.0,
     "limit": 150.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "loads",
   "verdict": "fail",
   "says": "220.2 W sent and 19.0 W lost at full load; 92.16% on the weighted mean",
   "broken": [
    {
     "on": [
      "device"
     ],
     "what": "distortion of the current at 25% load, as a share of the rated current",
     "value": 6.3978,
     "limit": 5.0,
     "unit": "%",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "device"
     ],
     "what": "distortion of the current at 50% load, as a share of the rated current",
     "value": 8.5479,
     "limit": 5.0,
     "unit": "%",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "device"
     ],
     "what": "distortion of the current at 75% load, as a share of the rated current",
     "value": 9.24,
     "limit": 5.0,
     "unit": "%",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "device"
     ],
     "what": "distortion of the current at 100% load, as a share of the rated current",
     "value": 8.4382,
     "limit": 5.0,
     "unit": "%",
     "sense": "at most",
     "holds": false
    }
   ],
   "nearest": [
    {
     "what": "tie 2",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 2 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "part:CLK1"
     ],
     "what": "voltage",
     "value": 176.3322,
     "limit": 250.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "surge",
   "verdict": "fail",
   "says": "the hardest hit is CLK1, voltage in a surge of 6 kV: 932 of 250 V",
   "broken": [
    {
     "on": [
      "part:DW2"
     ],
     "what": "voltage in a surge of 1 kV",
     "value": 642.0768,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:CLK1"
     ],
     "what": "voltage in a surge of 1 kV",
     "value": 642.1262,
     "limit": 250.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:QAL"
     ],
     "what": "voltage in a surge of 1 kV",
     "value": 642.1047,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:QBH"
     ],
     "what": "voltage in a surge of 1 kV",
     "value": 642.0768,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:DW1"
     ],
     "what": "voltage in a surge of 2 kV",
     "value": 636.6736,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:DW2"
     ],
     "what": "voltage in a surge of 2 kV",
     "value": 719.5738,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:CLK1"
     ],
     "what": "voltage in a surge of 2 kV",
     "value": 719.5516,
     "limit": 250.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:QAH"
     ],
     "what": "voltage in a surge of 2 kV",
     "value": 636.6736,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:QAL"
     ],
     "what": "voltage in a surge of 2 kV",
     "value": 719.6052,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:QBH"
     ],
     "what": "voltage in a surge of 2 kV",
     "value": 719.5738,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:QBL"
     ],
     "what": "voltage in a surge of 2 kV",
     "value": 636.6346,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:DW1"
     ],
     "what": "voltage in a surge of 6 kV",
     "value": 685.726,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:DW2"
     ],
     "what": "voltage in a surge of 6 kV",
     "value": 932.3915,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:CLK1"
     ],
     "what": "voltage in a surge of 6 kV",
     "value": 932.1766,
     "limit": 250.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:QAH"
     ],
     "what": "voltage in a surge of 6 kV",
     "value": 685.726,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:QAL"
     ],
     "what": "voltage in a surge of 6 kV",
     "value": 932.4256,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:QBH"
     ],
     "what": "voltage in a surge of 6 kV",
     "value": 932.3915,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "part:QBL"
     ],
     "what": "voltage in a surge of 6 kV",
     "value": 685.6631,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": false
    }
   ],
   "nearest": [
    {
     "what": "tie 3",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 3 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "part:QBL"
     ],
     "what": "voltage in a surge of 1 kV",
     "value": 538.3431,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "closing",
   "verdict": "pass",
   "says": "12.7 A when the contacts close at the peak, 0.9 A at the zero crossing",
   "broken": [],
   "nearest": [
    {
     "what": "tie 4",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 4 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "part:K1"
     ],
     "what": "rush when its contact closes at the mains' peak",
     "value": 12.7,
     "limit": 30.0,
     "unit": "A",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "weld",
   "verdict": "pass",
   "says": "the link stays at 7 V with sound contacts and reaches 168 V or more with a welded one",
   "broken": [],
   "nearest": [
    {
     "what": "tie 5",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 5 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "net:LINK"
     ],
     "what": "link voltage with one sound contact closed, so that a sound relay isn't called welded",
     "value": 6.6421,
     "limit": 40.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "sensing",
   "verdict": "pass",
   "says": "with the relays open the chip reads 100% of the mains",
   "broken": [],
   "nearest": [
    {
     "on": [
      "net:VL",
      "net:VN"
     ],
     "what": "what the chip reads of the mains with the relays open, as a share of what there is",
     "value": 100.0023,
     "limit": 98.0,
     "unit": "%",
     "sense": "at least",
     "holds": true
    },
    {
     "what": "tie 6",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 6 again",
     "holds": true,
     "value": 110,
     "limit": 100
    }
   ]
  },
  {
   "station": "unplugged",
   "verdict": "pass",
   "says": "the blades have 27 V or less from 0.1 s on",
   "broken": [],
   "nearest": [
    {
     "what": "tie 7",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 7 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "net:L",
      "net:N",
      "part:K1"
     ],
     "what": "voltage on the blades 0.1 s after unplugging, with K1 welded",
     "value": 26.51,
     "limit": 34.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "noise",
   "verdict": "fail",
   "says": "12 dB over the limit for homes at its worst",
   "broken": [
    {
     "on": [
      "net:L"
     ],
     "what": "noise over the limit for homes, at 4797 kHz",
     "value": 11.6,
     "limit": 0.0,
     "unit": "dB",
     "sense": "at most",
     "holds": false
    },
    {
     "on": [
      "net:N"
     ],
     "what": "noise over the limit for homes, at 4797 kHz",
     "value": 11.6,
     "limit": 0.0,
     "unit": "dB",
     "sense": "at most",
     "holds": false
    }
   ],
   "nearest": [
    {
     "what": "tie 8",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 8 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "what": "int",
     "holds": 1,
     "value": 7,
     "limit": -8
    }
   ]
  },
  {
   "station": "trip",
   "verdict": "fail",
   "says": "FAIL: the longest of 5104 islands lived 118.8 ms, and the rule allows 160 ms.",
   "broken": [
    {
     "on": [
      "device"
     ],
     "what": "distortion in the closed loop",
     "value": 9.8,
     "limit": 5.0,
     "unit": "%",
     "sense": "at most",
     "holds": false
    }
   ],
   "nearest": [
    {
     "what": "tie 9",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 9 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "device"
     ],
     "what": "healthy mains that cut it off",
     "value": 0.4,
     "limit": 0.5,
     "unit": "%",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "heat",
   "verdict": "pass",
   "says": "about 80 degC in the box; the nearest to its limit is T2 at 109 of 110 degC",
   "broken": [],
   "nearest": [
    {
     "on": [
      "part:T2"
     ],
     "what": "temperature at 50 degC and full load, estimated",
     "value": 109.3367,
     "limit": 110.0,
     "unit": "degC",
     "sense": "at most",
     "holds": true
    },
    {
     "on": [
      "part:T1"
     ],
     "what": "temperature at 50 degC and full load, estimated",
     "value": 109.3246,
     "limit": 110.0,
     "unit": "degC",
     "sense": "at most",
     "holds": true
    },
    {
     "on": [
      "part:MOV2"
     ],
     "what": "temperature at 50 degC and full load, estimated",
     "value": 79.7643,
     "limit": 85.0,
     "unit": "degC",
     "sense": "at most",
     "holds": true
    }
   ]
  }
 ],
 "design": {
  "name": "plug-in-250W-flyback-unfold-v3",
  "sense": {
   "line": "L",
   "neutral": "N"
  },
  "control": {
   "switching": "100 kHz",
   "push": "5 %",
   "gain": "3000 %",
   "most_push": "50 %"
  },
  "parts": {
   "CX1": {
    "type": "x2-1uF-22.5mm",
    "pins": {
     "1": "L",
     "2": "N"
    }
   },
   "RB1": {
    "type": "res",
    "ohms": "33 kohm",
    "watts": "2 W",
    "pins": {
     "1": "L",
     "2": "N"
    }
   },
   "F1": {
    "type": "fuse-6A3-ceramic-021506.3",
    "pins": {
     "1": "L",
     "2": "LF"
    }
   },
   "MOV2": {
    "type": "v14e150p",
    "pins": {
     "1": "LF",
     "2": "N"
    }
   },
   "K1": {
    "type": "relay-105C-gap3-finder",
    "pins": {
     "COIL": "RELAY1",
     "C1": "LF",
     "C2": "LR"
    }
   },
   "K2": {
    "type": "relay-105C-gap3-finder",
    "pins": {
     "COIL": "RELAY2",
     "C1": "N",
     "C2": "NR"
    }
   },
   "CL1": {
    "type": "coil-wuerth-47u-4A5",
    "pins": {
     "1": "LR",
     "2": "LC"
    }
   },
   "CL2": {
    "type": "coil-wuerth-47u-4A5",
    "pins": {
     "1": "NR",
     "2": "NC"
    }
   },
   "CX2": {
    "type": "x2-470nF-15mm",
    "pins": {
     "1": "LC",
     "2": "NC"
    }
   },
   "LCM1": {
    "type": "choke-wuerth-3m3-4A",
    "pins": {
     "A1": "LC",
     "A2": "AN",
     "B1": "NC",
     "B2": "BN"
    }
   },
   "DW1": {
    "type": "ufast-600V-2A-STTH2R06U",
    "pins": {
     "A": "AN",
     "K": "LINK"
    }
   },
   "DW2": {
    "type": "ufast-600V-2A-STTH2R06U",
    "pins": {
     "A": "BN",
     "K": "LINK"
    }
   },
   "CLK1": {
    "type": "ceramic",
    "value": "1 uF",
    "volts": "250 V",
    "pins": {
     "1": "LINK",
     "2": "HRET"
    }
   },
   "QAH": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "AH",
     "D": "LINK",
     "S": "AN"
    }
   },
   "QAL": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "AL",
     "D": "AN",
     "S": "BRET"
    }
   },
   "QBH": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "BH",
     "D": "LINK",
     "S": "BN"
    }
   },
   "QBL": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "BL",
     "D": "BN",
     "S": "BRET"
    }
   },
   "RS1": {
    "type": "shunt",
    "ohms": "0.01 ohm",
    "pins": {
     "1": "BRET",
     "2": "HRET"
    }
   },
   "CY1": {
    "type": "y2-2n2-Y5U",
    "pins": {
     "1": "PGND",
     "2": "HRET"
    }
   },
   "CIN1": {
    "type": "bulk-uhw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "CIN2": {
    "type": "bulk-uhw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "CIN3": {
    "type": "bulk-uhw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "CF1": {
    "type": "ceramic",
    "value": "10 uF",
    "volts": "100 V",
    "pins": {
     "1": "PV",
     "2": "PGND"
    }
   },
   "T1": {
    "type": "core-pq35-35-n97",
    "primary": "16",
    "secondary": "40",
    "magnetising": "10 uH",
    "pins": {
     "PV": "PV",
     "SW": "SW1",
     "SA": "SA1",
     "SR": "HRET"
    }
   },
   "Q1": {
    "type": "fet-low-200V-10m7",
    "pins": {
     "G": "PHASE1",
     "D": "SW1",
     "S": "PGND"
    }
   },
   "D1": {
    "type": "sic-650V-4A-STPSC4H065B",
    "pins": {
     "A": "SA1",
     "K": "LINK"
    }
   },
   "DC1": {
    "type": "ufast-600V-2A-STTH2R06U",
    "pins": {
     "A": "SW1",
     "K": "CL1X"
    }
   },
   "CC1": {
    "type": "ceramic",
    "value": "1 uF",
    "volts": "250 V",
    "pins": {
     "1": "CL1X",
     "2": "PV"
    }
   },
   "RC1": {
    "type": "res",
    "ohms": "4.7 kohm",
    "watts": "5 W",
    "pins": {
     "1": "CL1X",
     "2": "PV"
    }
   },
   "T2": {
    "type": "core-pq35-35-n97",
    "primary": "16",
    "secondary": "40",
    "magnetising": "10 uH",
    "pins": {
     "PV": "PV",
     "SW": "SW2",
     "SA": "SA2",
     "SR": "HRET"
    }
   },
   "Q2": {
    "type": "fet-low-200V-10m7",
    "pins": {
     "G": "PHASE2",
     "D": "SW2",
     "S": "PGND"
    }
   },
   "D2": {
    "type": "sic-650V-4A-STPSC4H065B",
    "pins": {
     "A": "SA2",
     "K": "LINK"
    }
   },
   "DC2": {
    "type": "ufast-600V-2A-STTH2R06U",
    "pins": {
     "A": "SW2",
     "K": "CL2X"
    }
   },
   "CC2": {
    "type": "ceramic",
    "value": "1 uF",
    "volts": "250 V",
    "pins": {
     "1": "CL2X",
     "2": "PV"
    }
   },
   "RC2": {
    "type": "res",
    "ohms": "4.7 kohm",
    "watts": "5 W",
    "pins": {
     "1": "CL2X",
     "2": "PV"
    }
   }
  },
  "why": "The varistor now sits behind a 6.3 A fuse, so a failed varistor is cleared by the fuse, and the fuse is rated to survive the surge. Magnetising inductance drops to 10 uH with a 16:40 turn ratio, so the fill and empty times at the peak fit inside one period and each switch is on for about half of it. Each relay is followed by a 47 uH coil, so closing at the mains peak draws less than the 30 A contact rating, and the X2 cap sits behind those coils. A ceramic on LINK holds the voltage when a relay has welded. The 5 % push and high gain give the islanding detector a stronger drift."
 }
}
"#),
    (r#"{"name": "PLUGS reference", "parts": {"T1": {"type": "core-pq32-30-n97", "primary": 5, "secondary": 18, "magnetising": "5.4 uH", "pins": {"PV": "PV", "SW": "SW1", "SA": "SA1", "SR": "HRET"}}, "Q1": {"type": "fet-low-200V-10m7", "pins": {"G": "PHASE1", "D": "SW1", "S": "PGND"}}, "D1": {"type": "ufast-600V-2A-STTH2R06U", "pins": {"A": "SW1", "K": "CL1"}}, "C9": {"type": "ceramic", "value": "100 nF", "volts": "250 V", "pins": {"1": "CL1", "2": "PV"}}, "R1": {"type": "res", "ohms": "3.9 kohm", "watts": "3 W", "pins": {"1": "CL1", "2": "PV"}}, "D3": {"type": "sic-1200V-2A-C4D02120E", "pins": {"A": "SA1", "K": "LINK"}}, "T2": {"type": "core-pq32-30-n97", "primary": 5, "secondary": 18, "magnetising": "5.4 uH", "pins": {"PV": "PV", "SW": "SW2", "SA": "SA2", "SR": "HRET"}}, "Q2": {"type": "fet-low-200V-10m7", "pins": {"G": "PHASE2", "D": "SW2", "S": "PGND"}}, "D2": {"type": "ufast-600V-2A-STTH2R06U", "pins": {"A": "SW2", "K": "CL2"}}, "C10": {"type": "ceramic", "value": "100 nF", "volts": "250 V", "pins": {"1": "CL2", "2": "PV"}}, "R2": {"type": "res", "ohms": "3.9 kohm", "watts": "3 W", "pins": {"1": "CL2", "2": "PV"}}, "D4": {"type": "sic-1200V-2A-C4D02120E", "pins": {"A": "SA2", "K": "LINK"}}, "C1": {"type": "bulk-upw1j222", "pins": {"+": "PV", "-": "PGND"}}, "C5": {"type": "ceramic", "value": "4.7 uF", "volts": "100 V", "pins": {"1": "PV", "2": "PGND"}}, "C2": {"type": "bulk-upw1j222", "pins": {"+": "PV", "-": "PGND"}}, "C6": {"type": "ceramic", "value": "4.7 uF", "volts": "100 V", "pins": {"1": "PV", "2": "PGND"}}, "C3": {"type": "bulk-upw1j222", "pins": {"+": "PV", "-": "PGND"}}, "C7": {"type": "ceramic", "value": "4.7 uF", "volts": "100 V", "pins": {"1": "PV", "2": "PGND"}}, "C4": {"type": "bulk-upw1j222", "pins": {"+": "PV", "-": "PGND"}}, "C8": {"type": "ceramic", "value": "4.7 uF", "volts": "100 V", "pins": {"1": "PV", "2": "PGND"}}, "C16": {"type": "x2-1uF-22.5mm", "pins": {"1": "LINK", "2": "HRET"}}, "RV2": {"type": "v14e150p", "pins": {"1": "LINK", "2": "HRET"}}, "RS": {"type": "shunt", "ohms": "20 mohm", "pins": {"1": "BRET", "2": "HRET"}}, "Q3": {"type": "fet-high-600V-180m", "pins": {"G": "AH", "D": "LINK", "S": "AC1"}}, "Q4": {"type": "fet-high-600V-180m", "pins": {"G": "AL", "D": "AC1", "S": "BRET"}}, "Q5": {"type": "fet-high-600V-180m", "pins": {"G": "BH", "D": "LINK", "S": "AC2"}}, "Q6": {"type": "fet-high-600V-180m", "pins": {"G": "BL", "D": "AC2", "S": "BRET"}}, "L1": {"type": "coil-wuerth-47u-4A5", "pins": {"1": "AC1", "2": "LC"}}, "L2": {"type": "coil-wuerth-47u-4A5", "pins": {"1": "AC2", "2": "NC"}}, "C23": {"type": "x2-470nF-15mm", "pins": {"1": "LC", "2": "NC"}}, "C42": {"type": "x2-220nF-15mm", "pins": {"1": "LE", "2": "NE"}}, "C24": {"type": "x2-220nF-15mm", "pins": {"1": "LF", "2": "NF"}}, "L3": {"type": "choke-wuerth-3m3-4A", "pins": {"A1": "LE", "A2": "LC", "B1": "NE", "B2": "NC"}}, "L4": {"type": "choke-wuerth-3m3-4A", "pins": {"A1": "LF", "A2": "LE", "B1": "NF", "B2": "NE"}}, "R24": {"type": "res", "ohms": "9.1 kohm", "watts": "0.25 W", "pins": {"1": "LF", "2": "XA"}}, "R46": {"type": "res", "ohms": "9.1 kohm", "watts": "0.25 W", "pins": {"1": "XA", "2": "XM"}}, "R47": {"type": "res", "ohms": "9.1 kohm", "watts": "0.25 W", "pins": {"1": "XM", "2": "XB"}}, "R25": {"type": "res", "ohms": "9.1 kohm", "watts": "0.25 W", "pins": {"1": "XB", "2": "NF"}}, "K1": {"type": "relay-105C-gap3-finder", "pins": {"COIL": "RELAY1", "C1": "LG", "C2": "LF"}}, "K2": {"type": "relay-105C-gap3-finder", "pins": {"COIL": "RELAY2", "C1": "N", "C2": "NF"}}, "F1": {"type": "fuse-6A3-ceramic-021506.3", "pins": {"1": "L", "2": "LG"}}, "RV1": {"type": "v14e150p", "pins": {"1": "LG", "2": "N"}}, "C39": {"type": "y1-4n7-Y5U", "pins": {"1": "PGND", "2": "HRET"}}, "C40": {"type": "y2-2n2-Y5U", "pins": {"1": "PGND", "2": "LE"}}, "C41": {"type": "y2-2n2-Y5U", "pins": {"1": "PGND", "2": "NE"}}}, "sense": {"line": "LG", "neutral": "N"}, "control": {}, "why": "The design of devices/micro-inverter.json with the nearest parts of the catalogue."}"#, r#"{"built": true, "score": 1.0, "ranked": true, "completeness": 1.0, "index": 1.0, "progress": 1.0, "missing": [], "figures": {"heat": 0.01771, "loss": 0.0736, "margin": 0.11004, "price": 50.518, "mass": 397.28}, "ratios": {"loss": 1.0, "margin": 1.0, "heat": 1.0, "price": 1.0, "mass": 1.0}, "least_margin": "loads, device: distortion of the current at 100% load, as a share of the rated current: 4.4498 of 5 %", "class_spec": {"specification": "PLUGS Specification, Part 1 (plug-connected devices), micro-inverter class rev 0, common rev 0, PLUGS-Alliance/plugs@a3e957b", "gate": {"passed": true, "failed": [], "missing_musts": [], "rule": "any hard limit broken, or a part missing that the device cannot be safe without, gives 0 and no rank"}, "merits": [{"id": "M1", "name": "Weighted efficiency", "how": "graded: 1 less the energy lost on the weighted mean of the loads", "key": "loss", "value": 0.0736, "weight": 0.35, "graded": true, "vs_reference": 1.0, "vs_best": 0.9348, "best": {"value": 0.0688, "design": "opus-5-5-round-3"}}, {"id": "M2", "name": "Night draw", "how": "not graded: the control board, the relays and the supply that run at night are given, the same for every hand-in", "graded": false, "weight": 0}, {"id": "M3", "name": "Energy from a standard year", "how": "not graded apart from M1: the tracker and the program are given, so a year's energy follows the weighted efficiency", "graded": false, "weight": 0}, {"id": "M4", "name": "Hot-day output", "how": "graded: the least headroom under a part's greatest temperature at 50 degC and full load, estimated", "key": "heat", "value": 0.01771, "weight": 0.15, "graded": true, "vs_reference": 1.0, "vs_best": 0.3333, "best": {"value": 0.07254, "design": "opus-5-5-round-3"}}, {"id": "M5", "name": "Energy kept in part shade", "how": "not graded: the tracker is given", "graded": false, "weight": 0}, {"id": "M6", "name": "Nuisance trips", "how": "not graded: the program is given. The trip station counts them for the whole device", "graded": false, "weight": 0}, {"id": "M7", "name": "Margin on the hard limits", "how": "graded: the least headroom under any hard limit, as a share of it", "key": "margin", "value": 0.11004, "weight": 0.2, "graded": true, "vs_reference": 1.0, "vs_best": 1.0, "best": {"value": 0.11004, "design": "reference"}}, {"id": "M8", "name": "Builds that pass", "how": "shown, weight 0 until PLUGS sets one: the share of 500 draws of the uncertain figures in which the hand-formula checks hold", "value": 97.6, "unit": "%", "weight": 0, "graded": false}, {"id": "M9", "name": "Price for each watt", "how": "graded: the parts at 1,000 pieces, mostly estimated", "key": "price", "value": 50.518, "weight": 0.15, "graded": true, "vs_reference": 1.0, "vs_best": 0.9334, "best": {"value": 47.155, "design": "opus-5-5-round-3"}}, {"id": "M10", "name": "Mass and volume", "how": "graded: the mass of the parts, mostly estimated. No volume, for a hand-in has no board", "key": "mass", "value": 397.28, "weight": 0.15, "graded": true, "vs_reference": 1.0, "vs_best": 0.9703, "best": {"value": 385.476, "design": "opus-5-5-round-3"}}, {"id": "M11", "name": "Warranty", "how": "not graded: a maker declares it", "graded": false, "weight": 0}, {"id": "M12", "name": "Swap and recover", "how": "not graded per hand-in: the box is given. Stage 5 of the Bench scores it for the whole device", "graded": false, "weight": 0}], "shared_core": "the shared core of design bench v2: margins, losses, cost and size, and how robust a design is", "core": {"parts": 45, "price_usd": 50.518, "mass_g": 397.28, "least_margin": "loads, device: distortion of the current at 100% load, as a share of the rated current: 4.4498 of 5 %", "builds_that_pass": 0.976}, "index_reference": 1.0, "index_best": 0.8161, "spreads": {"magnetising": "E: a gapped ferrite core is usually held to +-10 % of its inductance", "panel": "E: the panel's best voltage moves about 0.35 % for each degree, and a day spans some 25 degrees", "clock": "E: an oscillator inside a chip is held to about +-1 %", "mains": "K: CSA C235 and ANSI C84.1 range A runs from 0.95 to 1.05 of 120 V at the service, and B from 0.917 to 1.058; 0.90 is the twin's own low line"}, "note": "A diagnostic. No grade here is a target, a reward or a ranking for the first three passes of the loop."}, "specification": "PLUGS Specification, Part 1 (plug-connected devices), micro-inverter class rev 0, common rev 0, PLUGS-Alliance/plugs@a3e957b", "stamp": {"specification": "PLUGS Specification, Part 1 (plug-connected devices), micro-inverter class rev 0, common rev 0, PLUGS-Alliance/plugs@a3e957b", "specification_files": {"specification/classes/micro-inverter.json": "08be0db8ee2b8d31471fff7485829d655ea0d44022430b35fa31d1d564b95127", "specification/common.json": "b583be2918be0508564c13b184861b2d95b28370a1bd83d3189ca4cddfbb5820"}, "tests": "requirements/micro-inverter.json@f863236f3e08", "bench": "52 files of graders@cc1f028fffcc", "pool": "15 files@d7a9e42fa161", "weights": "bench/weights.json@477975a134f1", "id": "b0cb4a15ec72"}, "stations": [{"station": "stage", "verdict": "pass", "says": "at the peak it fills for 54% and empties for 40% of a period", "findings": [{"on": ["device"], "what": "the share of a period that the stage needs to fill and empty at the peak", "value": 93.7254, "limit": 98.0, "unit": "%", "sense": "at most", "holds": true}, {"on": ["device"], "what": "the share of a period that a switch is on", "value": 53.5645, "limit": 60.0, "unit": "%", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 0", "holds": true, "value": 90, "limit": 100}, {"what": "tie 0 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "ratings", "verdict": "pass", "says": "steady currents and voltages beside the sheets", "findings": [{"on": ["part:RV1"], "what": "steady voltage", "value": 132.0, "limit": 150.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:L1"], "what": "steady current", "value": 2.3148, "limit": 3.8, "unit": "A", "sense": "at most", "holds": true}, {"on": ["part:L2"], "what": "steady current", "value": 2.3148, "limit": 3.8, "unit": "A", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 1", "holds": true, "value": 90, "limit": 100}, {"what": "tie 1 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "loads", "verdict": "pass", "says": "250.06 W sent and 22.24 W lost at full load; 92.64% on the weighted mean", "findings": [{"on": ["device"], "what": "distortion of the current at 100% load, as a share of the rated current", "value": 4.4498, "limit": 5.0, "unit": "%", "sense": "at most", "holds": true}, {"on": ["part:T1"], "what": "flux", "value": 266.8983, "limit": 390.0, "unit": "mT", "sense": "at most", "holds": true}, {"on": ["part:T2"], "what": "flux", "value": 266.882, "limit": 390.0, "unit": "mT", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 2", "holds": true, "value": 90, "limit": 100}, {"what": "tie 2 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "surge", "verdict": "pass", "says": "the hardest hit is Q5, voltage in a surge of 6 kV: 407 of 600 V", "findings": [{"on": ["part:Q5"], "what": "voltage in a surge of 6 kV", "value": 407.1028, "limit": 600.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:Q4"], "what": "voltage in a surge of 6 kV", "value": 407.096, "limit": 600.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:Q5"], "what": "voltage in a surge of 2 kV", "value": 398.9245, "limit": 600.0, "unit": "V", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 3", "holds": true, "value": 90, "limit": 100}, {"what": "tie 3 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "closing", "verdict": "pass", "says": "16.5 A when the contacts close at the peak, 0.2 A at the zero crossing", "findings": [{"on": ["part:K1"], "what": "rush when its contact closes at the mains' peak", "value": 16.5, "limit": 30.0, "unit": "A", "sense": "at most", "holds": true}, {"on": ["part:K2"], "what": "rush when its contact closes at the mains' peak", "value": 16.5, "limit": 30.0, "unit": "A", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 4", "holds": true, "value": 90, "limit": 100}, {"what": "tie 4 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "weld", "verdict": "pass", "says": "the link stays at 11 V with sound contacts and reaches 168 V or more with a welded one", "findings": [{"on": ["net:LINK"], "what": "link voltage with one sound contact closed, so that a sound relay isn't called welded", "value": 10.7975, "limit": 40.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["part:K1"], "what": "link voltage that tells that it has welded, 0.1 s after K2 closes", "value": 167.6237, "limit": 80.0, "unit": "V", "sense": "at least", "holds": true}, {"on": ["part:K2"], "what": "link voltage that tells that it has welded, 0.1 s after K1 closes", "value": 167.6237, "limit": 80.0, "unit": "V", "sense": "at least", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 5", "holds": true, "value": 90, "limit": 100}, {"what": "tie 5 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "sensing", "verdict": "pass", "says": "with the relays open the chip reads 100% of the mains", "findings": [{"on": ["net:VL", "net:VN"], "what": "what the chip reads of the mains with the relays open, as a share of what there is", "value": 99.997, "limit": 98.0, "unit": "%", "sense": "at least", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 6", "holds": true, "value": 90, "limit": 100}, {"what": "tie 6 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "unplugged", "verdict": "pass", "says": "the blades have 20 V or less from 0.1 s on", "findings": [{"on": ["net:L", "net:N", "part:K2"], "what": "voltage on the blades 0.1 s after unplugging, with K2 welded", "value": 19.6972, "limit": 34.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["net:L", "net:N", "part:K1"], "what": "voltage on the blades 0.1 s after unplugging, with K1 welded", "value": 17.4675, "limit": 34.0, "unit": "V", "sense": "at most", "holds": true}, {"on": ["net:L", "net:N"], "what": "voltage on the blades 0.1 s after unplugging, as built", "value": 3.732, "limit": 34.0, "unit": "V", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 7", "holds": true, "value": 90, "limit": 100}, {"what": "tie 7 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "noise", "verdict": "pass", "says": "7 dB under the limit for homes at its worst", "findings": [{"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 8", "holds": true, "value": 90, "limit": 100}, {"what": "tie 8 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "trip", "verdict": "pass", "says": "PASS: the longest of 5104 islands lived 84.7 ms, and the rule allows 160 ms.", "findings": [{"on": ["device"], "what": "distortion in the closed loop", "value": 3.81, "limit": 5.0, "unit": "%", "sense": "at most", "holds": true}, {"on": ["device"], "what": "the longest island", "value": 84.7, "limit": 160.0, "unit": "ms", "sense": "at most", "holds": true}, {"on": ["device"], "what": "healthy mains that cut it off", "value": 0.2, "limit": 0.5, "unit": "%", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 9", "holds": true, "value": 90, "limit": 100}, {"what": "tie 9 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}, {"station": "heat", "verdict": "pass", "says": "about 84 degC in the box; the nearest to its limit is RV2 at 84 of 85 degC", "findings": [{"on": ["part:RV2"], "what": "temperature at 50 degC and full load, estimated", "value": 84.3803, "limit": 85.0, "unit": "degC", "sense": "at most", "holds": true}, {"on": ["part:RV1"], "what": "temperature at 50 degC and full load, estimated", "value": 84.3803, "limit": 85.0, "unit": "degC", "sense": "at most", "holds": true}, {"on": ["part:Q3"], "what": "temperature at 50 degC and full load, estimated", "value": 121.6189, "limit": 125.0, "unit": "degC", "sense": "at most", "holds": true}, {"what": "no limit", "holds": true, "value": 3}, {"what": "zero limit", "holds": true, "value": 3, "limit": 0}, {"what": "tie 10", "holds": true, "value": 90, "limit": 100}, {"what": "tie 10 again", "holds": true, "value": 110, "limit": 100}, {"what": "int", "holds": 1, "value": 7, "limit": -8}], "extra": 1}], "faults": ["f"]}"#, r#"{}"#, r#"{
 "built": true,
 "score": 1.0,
 "ranked": true,
 "completeness": 1.0,
 "index": 1.0,
 "progress": 1.0,
 "missing": [],
 "figures": {
  "heat": 0.01771,
  "loss": 0.0736,
  "margin": 0.11004,
  "price": 50.518,
  "mass": 397.28
 },
 "ratios": {
  "loss": 1.0,
  "margin": 1.0,
  "heat": 1.0,
  "price": 1.0,
  "mass": 1.0
 },
 "least_margin": "loads, device: distortion of the current at 100% load, as a share of the rated current: 4.4498 of 5 %",
 "faults": [
  "f"
 ],
 "stations": [
  {
   "station": "stage",
   "verdict": "pass",
   "says": "at the peak it fills for 54% and empties for 40% of a period",
   "broken": [],
   "nearest": [
    {
     "on": [
      "device"
     ],
     "what": "the share of a period that the stage needs to fill and empty at the peak",
     "value": 93.7254,
     "limit": 98.0,
     "unit": "%",
     "sense": "at most",
     "holds": true
    },
    {
     "what": "tie 0",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 0 again",
     "holds": true,
     "value": 110,
     "limit": 100
    }
   ]
  },
  {
   "station": "ratings",
   "verdict": "pass",
   "says": "steady currents and voltages beside the sheets",
   "broken": [],
   "nearest": [
    {
     "what": "tie 1",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 1 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "part:RV1"
     ],
     "what": "steady voltage",
     "value": 132.0,
     "limit": 150.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "loads",
   "verdict": "pass",
   "says": "250.06 W sent and 22.24 W lost at full load; 92.64% on the weighted mean",
   "broken": [],
   "nearest": [
    {
     "what": "tie 2",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 2 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "device"
     ],
     "what": "distortion of the current at 100% load, as a share of the rated current",
     "value": 4.4498,
     "limit": 5.0,
     "unit": "%",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "surge",
   "verdict": "pass",
   "says": "the hardest hit is Q5, voltage in a surge of 6 kV: 407 of 600 V",
   "broken": [],
   "nearest": [
    {
     "what": "tie 3",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 3 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "part:Q5"
     ],
     "what": "voltage in a surge of 6 kV",
     "value": 407.1028,
     "limit": 600.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "closing",
   "verdict": "pass",
   "says": "16.5 A when the contacts close at the peak, 0.2 A at the zero crossing",
   "broken": [],
   "nearest": [
    {
     "what": "tie 4",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 4 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "part:K1"
     ],
     "what": "rush when its contact closes at the mains' peak",
     "value": 16.5,
     "limit": 30.0,
     "unit": "A",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "weld",
   "verdict": "pass",
   "says": "the link stays at 11 V with sound contacts and reaches 168 V or more with a welded one",
   "broken": [],
   "nearest": [
    {
     "what": "tie 5",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 5 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "net:LINK"
     ],
     "what": "link voltage with one sound contact closed, so that a sound relay isn't called welded",
     "value": 10.7975,
     "limit": 40.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "sensing",
   "verdict": "pass",
   "says": "with the relays open the chip reads 100% of the mains",
   "broken": [],
   "nearest": [
    {
     "on": [
      "net:VL",
      "net:VN"
     ],
     "what": "what the chip reads of the mains with the relays open, as a share of what there is",
     "value": 99.997,
     "limit": 98.0,
     "unit": "%",
     "sense": "at least",
     "holds": true
    },
    {
     "what": "tie 6",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 6 again",
     "holds": true,
     "value": 110,
     "limit": 100
    }
   ]
  },
  {
   "station": "unplugged",
   "verdict": "pass",
   "says": "the blades have 20 V or less from 0.1 s on",
   "broken": [],
   "nearest": [
    {
     "what": "tie 7",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 7 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "net:L",
      "net:N",
      "part:K2"
     ],
     "what": "voltage on the blades 0.1 s after unplugging, with K2 welded",
     "value": 19.6972,
     "limit": 34.0,
     "unit": "V",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "noise",
   "verdict": "pass",
   "says": "7 dB under the limit for homes at its worst",
   "broken": [],
   "nearest": [
    {
     "what": "tie 8",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 8 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "what": "int",
     "holds": 1,
     "value": 7,
     "limit": -8
    }
   ]
  },
  {
   "station": "trip",
   "verdict": "pass",
   "says": "PASS: the longest of 5104 islands lived 84.7 ms, and the rule allows 160 ms.",
   "broken": [],
   "nearest": [
    {
     "what": "tie 9",
     "holds": true,
     "value": 90,
     "limit": 100
    },
    {
     "what": "tie 9 again",
     "holds": true,
     "value": 110,
     "limit": 100
    },
    {
     "on": [
      "device"
     ],
     "what": "distortion in the closed loop",
     "value": 3.81,
     "limit": 5.0,
     "unit": "%",
     "sense": "at most",
     "holds": true
    }
   ]
  },
  {
   "station": "heat",
   "verdict": "pass",
   "says": "about 84 degC in the box; the nearest to its limit is RV2 at 84 of 85 degC",
   "broken": [],
   "nearest": [
    {
     "on": [
      "part:RV2"
     ],
     "what": "temperature at 50 degC and full load, estimated",
     "value": 84.3803,
     "limit": 85.0,
     "unit": "degC",
     "sense": "at most",
     "holds": true
    },
    {
     "on": [
      "part:RV1"
     ],
     "what": "temperature at 50 degC and full load, estimated",
     "value": 84.3803,
     "limit": 85.0,
     "unit": "degC",
     "sense": "at most",
     "holds": true
    },
    {
     "on": [
      "part:Q3"
     ],
     "what": "temperature at 50 degC and full load, estimated",
     "value": 121.6189,
     "limit": 125.0,
     "unit": "degC",
     "sense": "at most",
     "holds": true
    }
   ]
  }
 ],
 "design": {
  "name": "PLUGS reference",
  "parts": {
   "T1": {
    "type": "core-pq32-30-n97",
    "primary": 5,
    "secondary": 18,
    "magnetising": "5.4 uH",
    "pins": {
     "PV": "PV",
     "SW": "SW1",
     "SA": "SA1",
     "SR": "HRET"
    }
   },
   "Q1": {
    "type": "fet-low-200V-10m7",
    "pins": {
     "G": "PHASE1",
     "D": "SW1",
     "S": "PGND"
    }
   },
   "D1": {
    "type": "ufast-600V-2A-STTH2R06U",
    "pins": {
     "A": "SW1",
     "K": "CL1"
    }
   },
   "C9": {
    "type": "ceramic",
    "value": "100 nF",
    "volts": "250 V",
    "pins": {
     "1": "CL1",
     "2": "PV"
    }
   },
   "R1": {
    "type": "res",
    "ohms": "3.9 kohm",
    "watts": "3 W",
    "pins": {
     "1": "CL1",
     "2": "PV"
    }
   },
   "D3": {
    "type": "sic-1200V-2A-C4D02120E",
    "pins": {
     "A": "SA1",
     "K": "LINK"
    }
   },
   "T2": {
    "type": "core-pq32-30-n97",
    "primary": 5,
    "secondary": 18,
    "magnetising": "5.4 uH",
    "pins": {
     "PV": "PV",
     "SW": "SW2",
     "SA": "SA2",
     "SR": "HRET"
    }
   },
   "Q2": {
    "type": "fet-low-200V-10m7",
    "pins": {
     "G": "PHASE2",
     "D": "SW2",
     "S": "PGND"
    }
   },
   "D2": {
    "type": "ufast-600V-2A-STTH2R06U",
    "pins": {
     "A": "SW2",
     "K": "CL2"
    }
   },
   "C10": {
    "type": "ceramic",
    "value": "100 nF",
    "volts": "250 V",
    "pins": {
     "1": "CL2",
     "2": "PV"
    }
   },
   "R2": {
    "type": "res",
    "ohms": "3.9 kohm",
    "watts": "3 W",
    "pins": {
     "1": "CL2",
     "2": "PV"
    }
   },
   "D4": {
    "type": "sic-1200V-2A-C4D02120E",
    "pins": {
     "A": "SA2",
     "K": "LINK"
    }
   },
   "C1": {
    "type": "bulk-upw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "C5": {
    "type": "ceramic",
    "value": "4.7 uF",
    "volts": "100 V",
    "pins": {
     "1": "PV",
     "2": "PGND"
    }
   },
   "C2": {
    "type": "bulk-upw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "C6": {
    "type": "ceramic",
    "value": "4.7 uF",
    "volts": "100 V",
    "pins": {
     "1": "PV",
     "2": "PGND"
    }
   },
   "C3": {
    "type": "bulk-upw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "C7": {
    "type": "ceramic",
    "value": "4.7 uF",
    "volts": "100 V",
    "pins": {
     "1": "PV",
     "2": "PGND"
    }
   },
   "C4": {
    "type": "bulk-upw1j222",
    "pins": {
     "+": "PV",
     "-": "PGND"
    }
   },
   "C8": {
    "type": "ceramic",
    "value": "4.7 uF",
    "volts": "100 V",
    "pins": {
     "1": "PV",
     "2": "PGND"
    }
   },
   "C16": {
    "type": "x2-1uF-22.5mm",
    "pins": {
     "1": "LINK",
     "2": "HRET"
    }
   },
   "RV2": {
    "type": "v14e150p",
    "pins": {
     "1": "LINK",
     "2": "HRET"
    }
   },
   "RS": {
    "type": "shunt",
    "ohms": "20 mohm",
    "pins": {
     "1": "BRET",
     "2": "HRET"
    }
   },
   "Q3": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "AH",
     "D": "LINK",
     "S": "AC1"
    }
   },
   "Q4": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "AL",
     "D": "AC1",
     "S": "BRET"
    }
   },
   "Q5": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "BH",
     "D": "LINK",
     "S": "AC2"
    }
   },
   "Q6": {
    "type": "fet-high-600V-180m",
    "pins": {
     "G": "BL",
     "D": "AC2",
     "S": "BRET"
    }
   },
   "L1": {
    "type": "coil-wuerth-47u-4A5",
    "pins": {
     "1": "AC1",
     "2": "LC"
    }
   },
   "L2": {
    "type": "coil-wuerth-47u-4A5",
    "pins": {
     "1": "AC2",
     "2": "NC"
    }
   },
   "C23": {
    "type": "x2-470nF-15mm",
    "pins": {
     "1": "LC",
     "2": "NC"
    }
   },
   "C42": {
    "type": "x2-220nF-15mm",
    "pins": {
     "1": "LE",
     "2": "NE"
    }
   },
   "C24": {
    "type": "x2-220nF-15mm",
    "pins": {
     "1": "LF",
     "2": "NF"
    }
   },
   "L3": {
    "type": "choke-wuerth-3m3-4A",
    "pins": {
     "A1": "LE",
     "A2": "LC",
     "B1": "NE",
     "B2": "NC"
    }
   },
   "L4": {
    "type": "choke-wuerth-3m3-4A",
    "pins": {
     "A1": "LF",
     "A2": "LE",
     "B1": "NF",
     "B2": "NE"
    }
   },
   "R24": {
    "type": "res",
    "ohms": "9.1 kohm",
    "watts": "0.25 W",
    "pins": {
     "1": "LF",
     "2": "XA"
    }
   },
   "R46": {
    "type": "res",
    "ohms": "9.1 kohm",
    "watts": "0.25 W",
    "pins": {
     "1": "XA",
     "2": "XM"
    }
   },
   "R47": {
    "type": "res",
    "ohms": "9.1 kohm",
    "watts": "0.25 W",
    "pins": {
     "1": "XM",
     "2": "XB"
    }
   },
   "R25": {
    "type": "res",
    "ohms": "9.1 kohm",
    "watts": "0.25 W",
    "pins": {
     "1": "XB",
     "2": "NF"
    }
   },
   "K1": {
    "type": "relay-105C-gap3-finder",
    "pins": {
     "COIL": "RELAY1",
     "C1": "LG",
     "C2": "LF"
    }
   },
   "K2": {
    "type": "relay-105C-gap3-finder",
    "pins": {
     "COIL": "RELAY2",
     "C1": "N",
     "C2": "NF"
    }
   },
   "F1": {
    "type": "fuse-6A3-ceramic-021506.3",
    "pins": {
     "1": "L",
     "2": "LG"
    }
   },
   "RV1": {
    "type": "v14e150p",
    "pins": {
     "1": "LG",
     "2": "N"
    }
   },
   "C39": {
    "type": "y1-4n7-Y5U",
    "pins": {
     "1": "PGND",
     "2": "HRET"
    }
   },
   "C40": {
    "type": "y2-2n2-Y5U",
    "pins": {
     "1": "PGND",
     "2": "LE"
    }
   },
   "C41": {
    "type": "y2-2n2-Y5U",
    "pins": {
     "1": "PGND",
     "2": "NE"
    }
   }
  },
  "sense": {
   "line": "LG",
   "neutral": "N"
  },
  "control": {},
  "why": "The design of devices/micro-inverter.json with the nearest parts of the catalogue."
 }
}
"#),
];

/// The names of the three kept files (in the order of KEEP), and the table `keep.py --table` prints of them.
pub const NAMES: [&str; 3] = ["opus-5-5-round-1.json", "haiku-5-5-round-3.json", "reference.json"];

pub const TABLE: &str = r#"| Design | Score | Complete | Index | Stations that fail | US$ |
|---|---|---|---|---|---|
| [haiku-5-5-round-3](haiku-5-5-round-3.json) | 0.00 | 95% | 0.75 | stage, loads, surge, noise, trip | 1.00 |
| [opus-5-5-round-1](opus-5-5-round-1.json) | 0.00 | 95% | 0.78 | unplugged, noise | 1.00 |
| [reference](reference.json) | 1.00 | 100% | 1.00 | none |  |"#;
