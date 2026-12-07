import { defineConfig, presetWind3 } from 'unocss';

export default defineConfig({
  presets: [presetWind3()],

  theme: {
    animation: {
      keyframes: {
        'platform-cable': '{to{stroke-dashoffset:-20}}',
        'platform-qr': '{50%{opacity:.4}}',
      },
      durations: { 'platform-cable': '1.4s', 'platform-qr': '1.2s' },
      timingFns: { 'platform-cable': 'linear', 'platform-qr': 'ease-in-out' },
      counts: { 'platform-cable': 'infinite', 'platform-qr': 'infinite' },
    },
    colors: {
      ink: {
        DEFAULT: '#f5f5f7',
        dim: '#9b9ba1',
        faint: 'rgba(255, 255, 255, 0.28)',
      },
      surface: {
        DEFAULT: '#141417',
        base: '#0b0b0d',
        raised: '#1b1b20',
      },
      line: 'rgba(255, 255, 255, 0.08)',
      accent: 'var(--accent)',
    },
  },

  shortcuts: {
    'win-btn':
      'grid h-full w-[46px] place-items-center border-0 bg-transparent text-ink-dim transition-colors hover:bg-white/6 hover:text-ink',
    'nav-item':
      'block border-0 bg-transparent px-3 py-[9px] text-left text-[#9b9ba1] rounded-lg no-underline transition-colors hover:bg-white/6 hover:text-ink',
    'text-caption': 'text-[11px] leading-4 text-ink-faint',
    'liquid-glass':
      'border border-white/12 shadow-[inset_0_1px_0_rgba(255,255,255,0.16),inset_0_-1px_0_rgba(255,255,255,0.03),0_10px_30px_rgba(0,0,0,0.24)]',
    'liquid-glass-menu':
      'border border-white/12 shadow-[inset_0_1px_0_rgba(255,255,255,0.14),0_18px_44px_rgba(0,0,0,0.45)]',
  },

  preflights: [
    {
      getCSS: () => `
        @keyframes aurora {
          0% { background-position: 0% 50%; }
          50% { background-position: 100% 50%; }
          100% { background-position: 0% 50%; }
        }

        :root {

          --window-radius: 30px;
          --accent: #e6e6ec;
          color-scheme: dark;
        }

        html,
        body,
        #app {
          height: 100%;
          margin: 0;
          overflow: hidden;
        }

        body {
          font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC',
            'Microsoft YaHei', sans-serif;
          font-size: 14px;
          line-height: 1.5;
          color: #f5f5f7;
          background: transparent;
          overflow: hidden;
          -webkit-font-smoothing: antialiased;
        }

        * {
          -webkit-tap-highlight-color: transparent;
        }


        [role='button']:focus,
        [role='button']:focus-visible {
          outline: none;
        }

        html,
        body {
          -webkit-touch-callout: none;
          overscroll-behavior: none;
        }

        html.is-mobile body,
        html.is-browser body {
          background: #0b0b0d;
        }

        html.is-browser body {
          background:
            radial-gradient(1100px 700px at 18% -10%, rgba(179, 136, 235, 0.16), transparent 60%),
            radial-gradient(900px 600px at 90% 110%, rgba(90, 169, 230, 0.14), transparent 60%),
            #101012;
        }

        @keyframes hue {
          from {
            filter: hue-rotate(0deg);
          }
          to {
            filter: hue-rotate(360deg);
          }
        }

        @keyframes hint-in {
          to {
            opacity: 1;
          }
        }

        * {
          scrollbar-width: thin;
          scrollbar-color: rgba(255, 255, 255, 0.14) transparent;
        }

        ::-webkit-scrollbar {
          width: 10px;
          height: 10px;
        }

        ::-webkit-scrollbar-track {
          background: transparent;
        }

        ::-webkit-scrollbar-thumb {
          background: rgba(255, 255, 255, 0.14);
          border: 3px solid transparent;
          border-radius: 8px;
          background-clip: content-box;
        }

        ::-webkit-scrollbar-thumb:hover {
          background: rgba(255, 255, 255, 0.24);
          background-clip: content-box;
        }
      `,
    },
  ],
});
