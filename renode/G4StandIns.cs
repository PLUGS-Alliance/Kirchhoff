//
// Stand-ins for the STM32G431 parts that Renode 1.17.1 has no model of, or whose model does not match the G4.
// These are OUR model, written from ST's CMSIS header and HAL/LL sources, not Renode's. RM0440 itself wasn't read.
// Everything that runs the instructions (CPU, NVIC, SysTick, MPU, exceptions), the GPIO ports, the two PWM timers
// and the independent watchdog are Renode's own models; see g431kb.repl.
//
using System;
using System.IO;
using System.Text;
using System.Collections.Generic;
using Antmicro.Renode.Core;
using Antmicro.Renode.Logging;
using Antmicro.Renode.Peripherals.Bus;
using Antmicro.Renode.Peripherals.Timers;
using Antmicro.Renode.Time;

namespace Antmicro.Renode.Peripherals.StandIns
{
    // A block of plain registers: what is written reads back. Subclasses change a few reads.
    public abstract class RegisterFile : IDoubleWordPeripheral, IKnownSize
    {
        protected RegisterFile(IMachine machine)
        {
            this.machine = machine;
            Reset();
        }

        public virtual void Reset()
        {
            regs.Clear();
            foreach(var kv in ResetValues())
            {
                regs[kv.Key] = kv.Value;
            }
        }

        protected abstract Dictionary<long, uint> ResetValues();

        protected uint Stored(long offset)
        {
            uint v;
            return regs.TryGetValue(offset, out v) ? v : 0u;
        }

        public virtual uint ReadDoubleWord(long offset)
        {
            Touch(offset, "R");
            return Stored(offset);
        }

        public virtual void WriteDoubleWord(long offset, uint value)
        {
            Touch(offset, "W");
            this.Log(LogLevel.Debug, "write 0x{0:X3} = 0x{1:X8}", offset, value);
            regs[offset] = value;
        }

        protected void Touch(long offset, string how)
        {
            var key = string.Format("{0}0x{1:X3}", how, offset);
            if(!touched.Contains(key))
            {
                touched.Add(key);
            }
        }

        public string Touched()
        {
            return string.Join(" ", touched);
        }

        public long Size => 0x400;

        protected readonly IMachine machine;
        protected readonly Dictionary<long, uint> regs = new Dictionary<long, uint>();
        private readonly List<string> touched = new List<string>();
    }

    // RCC: ready flags follow their enable bits at once (a real HSE takes ~2 ms, the PLL ~40 us); SWS follows SW.
    public class G4_RCC : RegisterFile
    {
        public G4_RCC(IMachine machine) : base(machine) { }

        protected override Dictionary<long, uint> ResetValues()
        {
            return new Dictionary<long, uint>
            {
                {0x00, 0x00000500}, // CR: HSION, HSIRDY
                {0x08, 0x00000005}, // CFGR: SW = SWS = HSI16
                {0x0C, 0x00001000}, // PLLCFGR
                {0x48, 0x00000100}, // AHB1ENR: FLASHEN
            };
        }

        public override uint ReadDoubleWord(long offset)
        {
            Touch(offset, "R");
            var v = Stored(offset);
            if(offset == 0x00)
            {
                if((v & (1u << 8)) != 0) v |= 1u << 10;   // HSIRDY
                if((v & (1u << 16)) != 0 && !CrystalDead) v |= 1u << 17;  // HSERDY
                if((v & (1u << 24)) != 0 && !CrystalDead) v |= 1u << 25;  // PLLRDY
            }
            if(offset == 0x08)
            {
                v = (v & ~0xCu) | ((v & 3u) << 2);       // SWS = SW
            }
            return v;
        }

        public override void WriteDoubleWord(long offset, uint value)
        {
            if(offset == 0x00)
            {
                value &= ~((1u << 10) | (1u << 17) | (1u << 25)); // ready flags are read-only
            }
            base.WriteDoubleWord(offset, value);
        }

        // Set to true to model a crystal that never starts.
        public bool CrystalDead { get; set; }
    }

    // FLASH interface: ACR reads back at once; the option registers hold what the factory left.
    public class G4_FLASH : RegisterFile
    {
        public G4_FLASH(IMachine machine, uint optr = 0xFFEFF8AA, uint wrp1ar = 0x0000003F, uint sec1r = 0x00000000) : base(machine)
        {
            Optr = optr; Wrp1ar = wrp1ar; Sec1r = sec1r;
            Reset();
        }

        protected override Dictionary<long, uint> ResetValues()
        {
            return new Dictionary<long, uint>
            {
                {0x00, 0x00000600}, // ACR: ICEN, DCEN, LATENCY 0
                {0x14, 0xC0000000}, // CR: LOCK, OPTLOCK
                {0x20, Optr},
                {0x2C, Wrp1ar},
                {0x30, 0x0000003F}, // WRP1BR: no area
                {0x70, Sec1r},
            };
        }

        public override uint ReadDoubleWord(long offset)
        {
            if(offset == 0x20 || offset == 0x2C || offset == 0x70)
            {
                OptionReads++;
                Touch(offset, "R");
                return offset == 0x20 ? Optr : offset == 0x2C ? Wrp1ar : Sec1r;
            }
            return base.ReadDoubleWord(offset);
        }

        public override void WriteDoubleWord(long offset, uint value)
        {
            if(offset == 0x08 || offset == 0x0C)
            {
                this.Log(LogLevel.Warning, "STAND-IN FLASH: write to {0} = 0x{1:X8} (an unlock attempt)", offset == 0x08 ? "KEYR" : "OPTKEYR", value);
                UnlockAttempts++;
            }
            if(offset == 0x14 && (value & ((1u << 17) | (1u << 16))) != 0)
            {
                this.Log(LogLevel.Error, "STAND-IN FLASH: CR = 0x{0:X8} asks for flash or option programming", value);
                UnlockAttempts++;
            }
            if(offset == 0x20 || offset == 0x2C || offset == 0x30 || offset == 0x70)
            {
                this.Log(LogLevel.Error, "STAND-IN FLASH: write to option register 0x{0:X3} = 0x{1:X8}", offset, value);
                UnlockAttempts++;
            }
            base.WriteDoubleWord(offset, value);
        }

        public uint Optr { get; set; }
        public uint Wrp1ar { get; set; }
        public uint Sec1r { get; set; }
        public int OptionReads { get; private set; }
        public int UnlockAttempts { get; private set; }
    }

    // PWR: plain registers with their reset values.
    public class G4_PWR : RegisterFile
    {
        public G4_PWR(IMachine machine) : base(machine) { }

        protected override Dictionary<long, uint> ResetValues()
        {
            return new Dictionary<long, uint>
            {
                {0x00, 0x00000200}, // CR1: VOS range 1
                {0x08, 0x00008000}, // CR3: EIWUL
                {0x80, 0x00000100}, // CR5: R1MODE = 1 (normal, not boost)
            };
        }
    }

    // OPAMP block (0x40010300): plain registers.
    public class G4_OPAMP : RegisterFile
    {
        public G4_OPAMP(IMachine machine) : base(machine) { }
        protected override Dictionary<long, uint> ResetValues() { return new Dictionary<long, uint>(); }
    }

    // TIM6, a basic timer, with the trigger output (TRGO) that Renode's STM32_Timer lacks (its MMS field is only a tag).
    public class G4_BasicTimer : IDoubleWordPeripheral, IKnownSize
    {
        public G4_BasicTimer(IMachine machine, ulong frequency)
        {
            this.machine = machine;
            timer = new LimitTimer(machine.ClockSource, frequency, this, "tim6", 0xFFFF + 1, Direction.Ascending, false, WorkMode.Periodic, true, true, 1);
            timer.LimitReached += OnUpdate;
            TRGO = new GPIO();
            IRQ = new GPIO();
            Reset();
        }

        public void Reset()
        {
            timer.Reset();
            cr1 = cr2 = dier = sr = cnt = psc = 0;
            arr = 0xFFFF;
            Updates = 0;
            TRGO.Set(false);
            IRQ.Set(false);
        }

        private void OnUpdate()
        {
            Updates++;
            sr |= 1;
            if(((cr2 >> 4) & 7) == 2)
            {
                TRGO.Set(true);
                TRGO.Set(false);
            }
            IRQ.Set((dier & 1) != 0 && (sr & 1) != 0);
        }

        private void Apply()
        {
            timer.Divider = psc + 1;
            timer.Limit = (ulong)arr + 1;
            timer.Enabled = (cr1 & 1) != 0;
        }

        public uint ReadDoubleWord(long offset)
        {
            switch(offset)
            {
                case 0x00: return cr1;
                case 0x04: return cr2;
                case 0x0C: return dier;
                case 0x10: return sr;
                case 0x24: return (uint)timer.Value;
                case 0x28: return psc;
                case 0x2C: return arr;
                default: return 0;
            }
        }

        public void WriteDoubleWord(long offset, uint value)
        {
            switch(offset)
            {
                case 0x00: cr1 = value; Apply(); break;
                case 0x04: cr2 = value; break;
                case 0x0C: dier = value; IRQ.Set((dier & 1) != 0 && (sr & 1) != 0); break;
                case 0x10: sr &= value; IRQ.Set((dier & 1) != 0 && (sr & 1) != 0); break;
                case 0x14: if((value & 1) != 0) { timer.Value = 0; } break;
                case 0x24: cnt = value; break;
                case 0x28: psc = value & 0xFFFF; break;   // takes effect at the next update on hardware; here at once
                case 0x2C: arr = value & 0xFFFF; if((cr1 & 1) != 0) { Apply(); } break;
                default:
                    this.Log(LogLevel.Warning, "STAND-IN TIM6: write to unmodelled 0x{0:X2} = 0x{1:X8}", offset, value);
                    break;
            }
        }

        public long Size => 0x400;
        public GPIO TRGO { get; }
        public GPIO IRQ { get; }
        public ulong Updates { get; private set; }

        private uint cr1, cr2, dier, sr, cnt, psc, arr;
        private readonly LimitTimer timer;
        private readonly IMachine machine;
    }

    // ADC1 + ADC2 + their common registers (0x50000000..0x500003FF). Renode's STM32_ADC_Common has 4-bit JSQx fields,
    // no external trigger for the injected group, no oversampling and one ADC per 0x400 window, so it can't stand in.
    // Input 0 is TIM6 TRGO. Conversions take sampling + 12.5 ADC cycles each (times the oversampling ratio) on a clock of
    // adcClock Hz. The values come from SetChannel / SetSine, in 12-bit steps.
    public class G4_ADC12 : IDoubleWordPeripheral, IKnownSize, IGPIOReceiver
    {
        public G4_ADC12(IMachine machine, ulong adcClock)
        {
            this.machine = machine;
            this.adcClock = adcClock;
            IRQ = new GPIO();
            for(int k = 0; k < 2; k++)
            {
                int which = k;
                regular[k] = new LimitTimer(machine.ClockSource, adcClock, this, "adc" + (k + 1) + "reg", 1000000, Direction.Ascending, false, WorkMode.OneShot, true, true, 1);
                regular[k].LimitReached += () => RegularDone(which);
                injected[k] = new LimitTimer(machine.ClockSource, adcClock, this, "adc" + (k + 1) + "inj", 1000000, Direction.Ascending, false, WorkMode.OneShot, true, true, 1);
                injected[k].LimitReached += () => InjectedDone(which);
            }
            for(int a = 0; a < 2; a++)
            {
                for(int c = 0; c < 19; c++)
                {
                    level[a, c] = 2048;
                }
            }
            Reset();
        }

        public void Reset()
        {
            for(int k = 0; k < 2; k++)
            {
                r[k] = new Dictionary<long, uint>();
                regular[k].Enabled = false;
                injected[k].Enabled = false;
                regBusy[k] = injBusy[k] = false;
            }
            ccr = 0;
            // the counters are the instrument's, not the chip's: they survive a chip reset
            IRQ.Set(false);
        }

        // Value in steps (0..4095) of channel `channel` on converter `adc` (1 or 2).
        public void SetChannel(int adc, int channel, int steps)
        {
            level[adc - 1, channel] = steps;
            sineAmp[adc - 1, channel] = 0;
        }

        // A sine: mid + amp * sin(2 pi hz t + phaseDeg).
        public void SetSine(int adc, int channel, int mid, int amp, double hz, double phaseDeg)
        {
            level[adc - 1, channel] = mid;
            sineAmp[adc - 1, channel] = amp;
            sineHz[adc - 1, channel] = hz;
            sinePhase[adc - 1, channel] = phaseDeg;
        }

        private uint Sample(int a, int channel)
        {
            double v = level[a, channel];
            if(sineAmp[a, channel] != 0)
            {
                var t = machine.ElapsedVirtualTime.TimeElapsed.TotalSeconds;
                v += sineAmp[a, channel] * Math.Sin(2 * Math.PI * sineHz[a, channel] * t + sinePhase[a, channel] * Math.PI / 180);
            }
            if(v < 0) v = 0;
            if(v > 4095) v = 4095;
            return (uint)Math.Round(v);
        }

        private static readonly double[] SamplingCycles = { 2.5, 6.5, 12.5, 24.5, 47.5, 92.5, 247.5, 640.5 };

        private double CyclesFor(int a, int channel)
        {
            uint smpr = channel < 10 ? Reg(a, 0x14) : Reg(a, 0x18);
            int place = 3 * (channel < 10 ? channel : channel - 10);
            return SamplingCycles[(smpr >> place) & 7] + 12.5;
        }

        private uint Reg(int a, long offset)
        {
            uint v;
            return r[a].TryGetValue(offset, out v) ? v : 0u;
        }

        private void SetReg(int a, long offset, uint v) { r[a][offset] = v; }

        // ---- the trigger from TIM6 ----
        public void OnGPIO(int number, bool value)
        {
            if(!value || Mute)
            {
                return;
            }
            Triggers++;
            for(int a = 0; a < 2; a++)
            {
                if(!Enabled(a))
                {
                    continue;
                }
                var cr = Reg(a, 0x08);
                var cfgr = Reg(a, 0x0C);
                var jsqr = Reg(a, 0x4C);
                // Regular group, hardware trigger
                if((cr & (1u << 2)) != 0 && ((cfgr >> 10) & 3) != 0)
                {
                    if(((cfgr >> 5) & 31) == 13) StartRegular(a); else WrongTrigger++;
                }
                // Injected group, hardware trigger
                if((cr & (1u << 3)) != 0 && ((jsqr >> 7) & 3) != 0)
                {
                    if(((jsqr >> 2) & 31) == 14) StartInjected(a); else WrongTrigger++;
                }
            }
        }

        private bool Enabled(int a) { return (Reg(a, 0x08) & 1) != 0; }

        private void StartRegular(int a)
        {
            if(regBusy[a]) { LateTriggers++; return; }
            var sqr1 = Reg(a, 0x30);
            int length = (int)(sqr1 & 15) + 1;
            double cycles = 0;
            for(int i = 0; i < length; i++)
            {
                cycles += CyclesFor(a, RegularChannel(a, i));
            }
            var cfgr2 = Reg(a, 0x10);
            if((cfgr2 & 1) != 0)
            {
                cycles *= 1 << (int)(((cfgr2 >> 2) & 7) + 1);
            }
            regBusy[a] = true;
            regIndex[a] = 0;
            regular[a].Value = 0;
            regular[a].Limit = (ulong)Math.Ceiling(cycles);
            regular[a].Enabled = true;
        }

        private int RegularChannel(int a, int i)
        {
            // SQ1 at SQR1[10:6], SQ2 [16:12], SQ3 [22:18], SQ4 [28:24]; only the first register is modelled.
            var sqr1 = Reg(a, 0x30);
            return (int)((sqr1 >> (6 + 6 * i)) & 31) % 19;
        }

        private void RegularDone(int a)
        {
            regular[a].Enabled = false;
            regBusy[a] = false;
            var sqr1 = Reg(a, 0x30);
            int length = (int)(sqr1 & 15) + 1;
            int ch = RegularChannel(a, length - 1);
            SetReg(a, 0x40, Sample(a, ch));
            var isr = Reg(a, 0x00);
            if((isr & (1u << 2)) != 0) isr |= 1u << 4; // OVR
            isr |= (1u << 1) | (1u << 2) | (1u << 3);  // EOSMP, EOC, EOS
            SetReg(a, 0x00, isr);
            RegularConversions++;
            // a software-started conversion clears ADSTART at the end of the sequence
            if(((Reg(a, 0x0C) >> 10) & 3) == 0)
            {
                SetReg(a, 0x08, Reg(a, 0x08) & ~(1u << 2));
            }
            UpdateIrq();
        }

        private void StartInjected(int a)
        {
            if(injBusy[a]) { LateTriggers++; return; }
            var jsqr = Reg(a, 0x4C);
            int length = (int)(jsqr & 3) + 1;
            double cycles = 0;
            for(int i = 0; i < length; i++)
            {
                cycles += CyclesFor(a, (int)((jsqr >> (9 + 6 * i)) & 31) % 19);
            }
            injBusy[a] = true;
            injected[a].Value = 0;
            injected[a].Limit = (ulong)Math.Ceiling(cycles);
            injected[a].Enabled = true;
        }

        private void InjectedDone(int a)
        {
            injected[a].Enabled = false;
            injBusy[a] = false;
            var jsqr = Reg(a, 0x4C);
            int length = (int)(jsqr & 3) + 1;
            for(int i = 0; i < length; i++)
            {
                int ch = (int)((jsqr >> (9 + 6 * i)) & 31) % 19;
                SetReg(a, 0x80 + 4 * i, Sample(a, ch));
                lastInjected[a, i] = Reg(a, 0x80 + 4 * i);
            }
            SetReg(a, 0x00, Reg(a, 0x00) | (1u << 5) | (1u << 6)); // JEOC, JEOS
            InjectedSequences++;
            UpdateIrq();
        }

        private void UpdateIrq()
        {
            bool on = false;
            for(int a = 0; a < 2; a++)
            {
                on |= (Reg(a, 0x00) & Reg(a, 0x04) & 0x7FF) != 0;
            }
            if(on && !IRQ.IsSet) IrqRaises++;
            IRQ.Set(on);
        }

        public uint ReadDoubleWord(long offset)
        {
            if(offset >= 0x300)
            {
                if(offset == 0x308) return ccr;
                if(offset == 0x300) return Reg(0, 0x00) | (Reg(1, 0x00) << 16);
                return 0;
            }
            int a = (int)(offset >> 8);
            long o = offset & 0xFF;
            if(a > 1) return 0;
            switch(o)
            {
                case 0x08:
                    // ADCAL (bit 31) ends at once; ADEN/ADSTART/JADSTART read back
                    return Reg(a, 0x08) & ~(1u << 31);
                case 0x40:
                    DrReads++;
                    var isr = Reg(a, 0x00) & ~(1u << 2); // reading DR clears EOC
                    SetReg(a, 0x00, isr);
                    UpdateIrq();
                    return Reg(a, 0x40);
                case 0x80: case 0x84: case 0x88: case 0x8C:
                    JdrReads++;
                    return Reg(a, o);
                default:
                    return Reg(a, o);
            }
        }

        public void WriteDoubleWord(long offset, uint value)
        {
            if(offset >= 0x300)
            {
                if(offset == 0x308) ccr = value;
                return;
            }
            int a = (int)(offset >> 8);
            long o = offset & 0xFF;
            if(a > 1) return;
            switch(o)
            {
                case 0x00: // ISR: write 1 to clear
                    SetReg(a, 0x00, Reg(a, 0x00) & ~value);
                    UpdateIrq();
                    break;
                case 0x04:
                    SetReg(a, 0x04, value);
                    UpdateIrq();
                    break;
                case 0x08:
                {
                    var old = Reg(a, 0x08);
                    var v = value & ~(1u << 31); // calibration done at once
                    if((value & (1u << 1)) != 0) v &= ~1u; // ADDIS
                    v &= ~(1u << 1);
                    if((value & 1) != 0 && (old & 1) == 0)
                    {
                        SetReg(a, 0x00, Reg(a, 0x00) | 1u); // ADRDY
                    }
                    if((value & (1u << 4)) != 0) v &= ~(1u << 2); // ADSTP
                    if((value & (1u << 5)) != 0) v &= ~(1u << 3); // JADSTP
                    v &= ~((1u << 4) | (1u << 5));
                    SetReg(a, 0x08, v);
                    // software start of the regular group
                    if((value & (1u << 2)) != 0 && (v & 1) != 0 && ((Reg(a, 0x0C) >> 10) & 3) == 0)
                    {
                        StartRegular(a);
                    }
                    if((value & (1u << 3)) != 0 && (v & 1) != 0 && ((Reg(a, 0x4C) >> 7) & 3) == 0)
                    {
                        StartInjected(a);
                    }
                    UpdateIrq();
                    break;
                }
                case 0x80: case 0x84: case 0x88: case 0x8C: case 0x40:
                    break; // read-only
                default:
                    SetReg(a, o, value);
                    break;
            }
        }

        public string Summary()
        {
            var sb = new StringBuilder();
            sb.AppendFormat("triggers={0} injected_sequences={1} regular_conversions={2} irq_raises={3} jdr_reads={4} dr_reads={5} late_triggers={6} wrong_trigger_select={7}\n",
                Triggers, InjectedSequences, RegularConversions, IrqRaises, JdrReads, DrReads, LateTriggers, WrongTrigger);
            for(int a = 0; a < 2; a++)
            {
                sb.AppendFormat("ADC{0}: CR=0x{1:X8} CFGR=0x{2:X8} CFGR2=0x{3:X8} SMPR1=0x{4:X8} SMPR2=0x{5:X8} SQR1=0x{6:X8} JSQR=0x{7:X8} IER=0x{8:X8} ISR=0x{9:X8} DR={10} JDR=[{11},{12},{13},{14}]\n",
                    a + 1, Reg(a, 0x08), Reg(a, 0x0C), Reg(a, 0x10), Reg(a, 0x14), Reg(a, 0x18), Reg(a, 0x30), Reg(a, 0x4C), Reg(a, 0x04), Reg(a, 0x00), Reg(a, 0x40),
                    Reg(a, 0x80), Reg(a, 0x84), Reg(a, 0x88), Reg(a, 0x8C));
            }
            sb.AppendFormat("CCR=0x{0:X8}", ccr);
            return sb.ToString();
        }

        public long Size => 0x400;
        public GPIO IRQ { get; }
        // A test switch: when true, the converters ignore TIM6's trigger, so the control interrupt stops.
        public bool Mute { get; set; }
        public ulong Triggers { get; private set; }
        public ulong InjectedSequences { get; private set; }
        public ulong RegularConversions { get; private set; }
        public ulong IrqRaises { get; private set; }
        public ulong JdrReads { get; private set; }
        public ulong DrReads { get; private set; }
        public ulong LateTriggers { get; private set; }
        public ulong WrongTrigger { get; private set; }

        private uint ccr;
        private readonly Dictionary<long, uint>[] r = new Dictionary<long, uint>[2];
        private readonly LimitTimer[] regular = new LimitTimer[2];
        private readonly LimitTimer[] injected = new LimitTimer[2];
        private readonly bool[] regBusy = new bool[2];
        private readonly bool[] injBusy = new bool[2];
        private readonly int[] regIndex = new int[2];
        private readonly double[,] level = new double[2, 19];
        private readonly double[,] sineAmp = new double[2, 19];
        private readonly double[,] sineHz = new double[2, 19];
        private readonly double[,] sinePhase = new double[2, 19];
        private readonly uint[,] lastInjected = new uint[2, 4];
        private readonly ulong adcClock;
        private readonly IMachine machine;
    }

    // Not a chip part: a probe on the pins, like a logic analyser. Inputs 0-15 are port A, 16-31 port B.
    public class PinProbe : IGPIOReceiver, IDoubleWordPeripheral, IKnownSize
    {
        public PinProbe(IMachine machine)
        {
            this.machine = machine;
        }

        // An instrument outside the chip: a chip reset does not clear what it has seen. It counts the resets.
        public void Reset()
        {
            Resets++;
            if(log != null)
            {
                log.WriteLine("{0},RESET,1", (ulong)machine.ElapsedVirtualTime.TimeElapsed.TotalMicroseconds);
                log.Flush();
            }
        }

        public int Resets { get; private set; }

        public void OnGPIO(int number, bool value)
        {
            if(number < 0 || number >= 32 || state[number] == value) return;
            var now = (ulong)machine.ElapsedVirtualTime.TimeElapsed.TotalMicroseconds;
            if(state[number]) highMicros[number] += now - since[number];
            since[number] = now;
            state[number] = value;
            if(value) rises[number]++; else falls[number]++;
            if(log != null && (watch & (1u << number)) != 0)
            {
                log.WriteLine("{0},{1},{2}", now, Name(number), value ? 1 : 0);
                log.Flush();
            }
        }

        public void OpenLog(string path, uint watchMask)
        {
            log = new StreamWriter(path, false);
            log.WriteLine("t_us,pin,level");
            watch = watchMask;
        }

        public void CloseLog()
        {
            if(log != null) { log.Flush(); log.Close(); log = null; }
        }

        // On the bus only so that the monitor can reach it by name; the chip has nothing here (0x60000000 is FMC space, absent on the G431).
        public uint ReadDoubleWord(long offset) { return 0; }
        public void WriteDoubleWord(long offset, uint value) { }
        public long Size => 0x10;

        private static string Name(int n) { return (n < 16 ? "PA" : "PB") + (n % 16); }

        public string Summary()
        {
            var now = (ulong)machine.ElapsedVirtualTime.TimeElapsed.TotalMicroseconds;
            var sb = new StringBuilder();
            sb.AppendFormat("t={0} us, chip resets seen={1}\n", now, Resets - 1);
            for(int i = 0; i < 32; i++)
            {
                if(rises[i] == 0 && falls[i] == 0 && !state[i]) continue;
                var high = highMicros[i] + (state[i] ? now - since[i] : 0);
                sb.AppendFormat("{0}: level={1} rises={2} falls={3} high_us={4}\n", Name(i), state[i] ? 1 : 0, rises[i], falls[i], high);
            }
            return sb.ToString();
        }

        private readonly bool[] state = new bool[32];
        private readonly ulong[] rises = new ulong[32];
        private readonly ulong[] falls = new ulong[32];
        private readonly ulong[] highMicros = new ulong[32];
        private readonly ulong[] since = new ulong[32];
        private StreamWriter log;
        private uint watch;
        private readonly IMachine machine;
    }
}
