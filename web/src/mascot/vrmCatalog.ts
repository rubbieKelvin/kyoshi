export interface VrmProfile {
  file: string;
  label: string;
  energy: number;
  headTilt: number;
  armRelaxZ: number;
  baseMood: "neutral" | "happy" | "playful" | "curious" | "focused";
  gazeSpeed: number;
}

export const VRM_CATALOG: readonly VrmProfile[] = [
  { file: "AstroNacho_VRM.vrm", label: "Astro Nacho", energy: 1.15, headTilt: 0.04, armRelaxZ: 1.18, baseMood: "happy", gazeSpeed: 1.1 },
  { file: "AjoMajo_VRM.vrm", label: "Ajo Majo", energy: 1.05, headTilt: -0.05, armRelaxZ: 1.15, baseMood: "playful", gazeSpeed: 1.25 },
  { file: "AlienTeen_VRM.vrm", label: "Alien Teen", energy: 1.1, headTilt: 0.08, armRelaxZ: 1.16, baseMood: "curious", gazeSpeed: 1.35 },
  { file: "CoolThief_VRM.vrm", label: "Cool Thief", energy: 0.92, headTilt: -0.06, armRelaxZ: 1.2, baseMood: "focused", gazeSpeed: 0.9 },
  { file: "CoolTiki_VRM.vrm", label: "Cool Tiki", energy: 1.12, headTilt: 0.03, armRelaxZ: 1.14, baseMood: "happy", gazeSpeed: 1.05 },
  { file: "CursedAmy_VRM.vrm", label: "Cursed Amy", energy: 0.9, headTilt: 0.1, armRelaxZ: 1.18, baseMood: "curious", gazeSpeed: 1.4 },
  { file: "Cyberpal_VRM.vrm", label: "Cyberpal", energy: 1.0, headTilt: -0.02, armRelaxZ: 1.18, baseMood: "focused", gazeSpeed: 1.15 },
  { file: "JokerDude_VRM.vrm", label: "Joker Dude", energy: 1.25, headTilt: -0.07, armRelaxZ: 1.16, baseMood: "playful", gazeSpeed: 1.3 },
  { file: "Juanita_VRM.vrm", label: "Juanita", energy: 1.05, headTilt: 0.05, armRelaxZ: 1.15, baseMood: "happy", gazeSpeed: 1.0 },
  { file: "LeafBoy_VRM.vrm", label: "Leaf Boy", energy: 0.95, headTilt: 0.04, armRelaxZ: 1.16, baseMood: "neutral", gazeSpeed: 0.95 },
  { file: "MrBush_VRM.vrm", label: "Mr. Bush", energy: 0.85, headTilt: 0.02, armRelaxZ: 1.12, baseMood: "neutral", gazeSpeed: 0.8 },
  { file: "NutBot_VRM.vrm", label: "Nut Bot", energy: 1.08, headTilt: 0.09, armRelaxZ: 1.18, baseMood: "curious", gazeSpeed: 1.45 },
  { file: "SnailKid_VRM.vrm", label: "Snail Kid", energy: 0.88, headTilt: 0.06, armRelaxZ: 1.15, baseMood: "playful", gazeSpeed: 0.85 },
  { file: "StitchWitch_VRM.vrm", label: "Stitch Witch", energy: 1.04, headTilt: -0.05, armRelaxZ: 1.18, baseMood: "curious", gazeSpeed: 1.2 },
];

export function getVrmProfile(file: string): VrmProfile {
  return VRM_CATALOG.find((v) => v.file === file) ?? VRM_CATALOG[0];
}
