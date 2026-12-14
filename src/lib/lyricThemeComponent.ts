import LyricsRippleTheme from '../components/LyricsRippleTheme.vue';
import LyricsFlightTheme from '../components/LyricsFlightTheme.vue';
import LyricsWanderingPlanetTheme from '../components/LyricsWanderingPlanetTheme.vue';
import LyricsCoverScanTheme from '../components/LyricsCoverScanTheme.vue';
import LyricsRetroFutureTheme from '../components/LyricsRetroFutureTheme.vue';
import LyricsCodeRainTheme from '../components/LyricsCodeRainTheme.vue';
import LyricsSwordLakeTheme from '../components/LyricsSwordLakeTheme.vue';
import LyricsNeonTerminalTheme from '../components/LyricsNeonTerminalTheme.vue';
import LyricsArcWeldTheme from '../components/LyricsArcWeldTheme.vue';
import LyricsRailTheme from '../components/LyricsRailTheme.vue';
import LyricsInkTheme from '../components/LyricsInkTheme.vue';
import LyricsBookTheme from '../components/LyricsBookTheme.vue';
import LyricsFlowLightTheme from '../components/LyricsFlowLightTheme.vue';
import LyricsNightMarketTheme from '../components/LyricsNightMarketTheme.vue';
import LyricsGeometryTheme from '../components/LyricsGeometryTheme.vue';
import LyricsChristmasTheme from '../components/LyricsChristmasTheme.vue';
import LyricsTyndallTheme from '../components/LyricsTyndallTheme.vue';
import LyricsBlobTheme from '../components/LyricsBlobTheme.vue';
import LyricsContourTheme from '../components/LyricsContourTheme.vue';
import LyricsWisteriaTheme from '../components/LyricsWisteriaTheme.vue';
import SnowWriting from '../components/SnowWriting.vue';
import LyricsStarVortexTheme from '../components/LyricsStarVortexTheme.vue';

const themes = {
  ripple: LyricsRippleTheme,
  flight: LyricsFlightTheme,
  'wandering-planet': LyricsWanderingPlanetTheme,
  'cover-scan': LyricsCoverScanTheme,
  'retro-future': LyricsRetroFutureTheme,
  'code-rain': LyricsCodeRainTheme,
  'sword-lake': LyricsSwordLakeTheme,
  'neon-terminal': LyricsNeonTerminalTheme,
  'arc-weld': LyricsArcWeldTheme,
  rail: LyricsRailTheme,
  ink: LyricsInkTheme,
  book: LyricsBookTheme,
  backlight: LyricsFlowLightTheme,
  nightmarket: LyricsNightMarketTheme,
  geometry: LyricsGeometryTheme,
  christmas: LyricsChristmasTheme,
  starfield: LyricsTyndallTheme,
  blob: LyricsBlobTheme,
  contour: LyricsContourTheme,
  wisteria: LyricsWisteriaTheme,
  'snow-writing': SnowWriting,
  'star-vortex': LyricsStarVortexTheme,
} as const;

export function resolveLyricTheme(id: string) {
  return themes[id as keyof typeof themes] ?? LyricsFlowLightTheme;
}
