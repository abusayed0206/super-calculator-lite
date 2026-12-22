//! Color graphing calculator (SH7305) machine: boot block, OS and peripherals.
pub mod panel;
use sh_cpu::{bcd,Bus,Cpu,Fault,Width};
use std::collections::BTreeMap;
const BASE:u32=0x20000;
const ENTRY:u32=0xa0020008;
#[derive(Debug,PartialEq)]
pub enum Error { InvalidImage, Read(u32,Width), Write(u32,Width,u32), Alignment(u32) }

const FLASH:usize=32<<20;
/// Monochrome controller of the fx-9860GII and GIII series: register select at 0xb4000000,
/// data at 0xb4010000, 32 bytes per row with the visible 16 starting at byte 4. The GII
/// takes row and column through register 4 and data through 7, the GIII uses 8 and 10.
struct Mono{gii:bool,reg:u8,x:usize,y:usize,ram:[u8;32*128]}
impl Mono{
    fn write(&mut self,a:u32,v:u8){
        if a&0x10000==0 {self.reg=v;return}
        match self.reg {
            4 if self.gii&&v&0xc0==0xc0=>self.y=usize::from(v&0x3f),
            4 if self.gii=>self.x=4+usize::from(v&15),
            7 if self.gii=>{self.ram[self.y*32+self.x]=v;self.x=(self.x+1)&31}
            8 if v&0x80!=0=>self.y=usize::from(v&0x7f),
            8=>self.x=usize::from(v&31),
            10=>{self.ram[self.y*32+self.x]=v;self.x=(self.x+1)&31}
            _=>(),// shortcut: contrast, power and mode registers are ignored, add them if a guest shows them.
        }
    }
    fn read(&mut self,a:u32)->u8{
        if a&0x10000==0||self.reg!=if self.gii {7} else {10} {return 0}
        let v=self.ram[self.y*32+self.x];self.x=(self.x+1)&31;v
    }
}
pub struct Board{
    mono:Option<Mono>,
    flash:Vec<u8>, flash_state:u8, flash_busy:(u64,u16), flash_buf:Vec<(usize,u16)>, flash_left:i32,
    ram:Vec<u8>,
    scratch:Vec<u8>, xy:Vec<u8>, video:Vec<u8>,
    regs:BTreeMap<u32,u8>,
    counter:u8,
    pub writes:usize,
    lcd_index:u16, lcd_regs:Vec<u16>, lcd_x:u32, lcd_y:u32,
    /// R61524 GRAM as seen on the panel, row-major RGB565.
    pub frame:Vec<u16>,
    pub frames:usize,
    /// Diagnostic histogram of peripheral reads, when enabled.
    pub io_log:Option<std::collections::HashMap<u32,u64>>,
    /// Diagnostic: print peripheral accesses in this range (COLOR_TRACE_IO=start-end, hex).
    trace:Option<(u32,u32)>,
    /// Guest time in CPU cycles (one per instruction, IPS per second).
    pub clock:u64,
    acc:[u64;10],
    imr:[u8;13],
    keys:[u16;6], key_status:u8, key_enable:u8,
    /// Warm resets through the reset vector.
    pub resets:usize,
    bcd_carry:u32,
    pub bcd_odd:usize,
    sh3:bool,
}
/// Guest cycles per second; one instruction is one cycle.
pub const IPS:u64=64_000_000;
const PPHI:u64=29_491_200;
// INTEVT, IPR address, IPR shift, IMR index, IMR bit.
// shortcut: ETMU1-5 IPR/IMR positions follow the SH7724 pattern and are unverified on this OS.
const SOURCES:[(u32,u32,u32,usize,u8);12]=[
    (0x400,0xa4080000,12,4,0x10),(0x420,0xa4080000,8,4,0x20),(0x440,0xa4080000,4,4,0x40),
    (0x9e0,0xa4080024,12,6,0x08),(0xc20,0xa4080018,8,5,0x02),(0xc40,0xa4080018,4,5,0x04),
    (0x900,0xa4080010,4,2,0x01),(0xd00,0xa4080024,8,6,0x04),(0xfa0,0xa4080024,4,6,0x02),
    (0xaa0,0xa4080028,12,10,0x02),(0xbe0,0xa4080014,12,5,0x80),(0x560,0xa4080004,12,4,0x08)];
const ETMU:[u32;6]=[0xa44d0030,0xa44d0050,0xa44d0070,0xa44d0090,0xa44d00b0,0xa44d00d0];
pub const WIDTH:usize=396; pub const HEIGHT:usize=224;

impl Board{
    /// `rom` is the OS segment; `boot` the 128 KiB boot block from the same update payload.
    pub fn new(rom:&[u8],boot:Option<&[u8]>)->Result<Self,Error>{
        if rom.len()!=0xb40000 || !rom.starts_with(b"CASIOWIN") {return Err(Error::InvalidImage)}
        if boot.is_some_and(|b|b.len()!=BASE as usize) {return Err(Error::InvalidImage)}
        let mut flash=vec![0xff;FLASH];flash[BASE as usize..][..rom.len()].copy_from_slice(rom);
        if let Some(b)=boot {
            flash[..b.len()].copy_from_slice(b);
            // Updates leave the factory's product ID erased. The fx-CG100 family stops when
            // its settings page (HOME, SETTINGS) looks for one, so supply a made-up ID.
            let id=&mut flash[0x1ffd0..0x1ffd8];
            if id==[0xff;8] {id.copy_from_slice(b"CalcRev ")}
        }
        Ok(Self::with_flash(flash,None))
    }
    fn with_flash(flash:Vec<u8>,mono:Option<Mono>)->Self{
        Self{mono,flash,flash_state:0,flash_busy:(0,0),flash_buf:Vec::new(),flash_left:0,ram:vec![0;8<<20],video:vec![0;2<<20],xy:vec![0;20480],scratch:vec![0;0x8000],regs:BTreeMap::new(),counter:0,writes:0,lcd_index:0,lcd_regs:vec![0;0x800],lcd_x:0,lcd_y:0,frame:vec![0;WIDTH*HEIGHT],frames:0,io_log:None,clock:0,acc:[0;10],imr:[0xff;13],keys:[0;6],key_status:0,key_enable:0,resets:0,bcd_carry:0,bcd_odd:0,sh3:false,
            trace:std::env::var("COLOR_TRACE_IO").ok().and_then(|v|{let (a,b)=v.split_once('-')?;Some((u32::from_str_radix(a,16).ok()?,u32::from_str_radix(b,16).ok()?))})}
    }
    fn memory(&mut self,addr:u32,w:Width)->Option<&mut [u8]>{
        if let Some(log)=&mut self.io_log {if !(0x8c000000..0x8d000000).contains(&addr)&&!(0xac000000..0xad000000).contains(&addr) {*log.entry(addr&!0xfff|1).or_default()+=1}}
        let physical=addr&0x1fffffff;
        let (region,offset)=match addr {
            0xe5200000..=0xe5200fff=>(&mut self.xy,addr-0xe5200000+16384),
            0xe5007000..=0xe5008fff=>(&mut self.xy,addr-0xe5007000),
            0xe5017000..=0xe5018fff=>(&mut self.xy,addr-0xe5017000+8192),
            0xfe200000..=0xfe3fffff=>(&mut self.video,addr-0xfe200000),
            // SH-3 on-chip memory; the unused color video buffer holds it.
            0xa5000000..=0xa560ffff if self.sh3=>(&mut self.video,(addr-0xa5000000)&0x1fffff),
            // fx-CG10/20 RAM sits at 0x88000000; fx-CG50 uses 0x8c000000. Both alias one buffer.
            0x88000000..=0x887fffff|0xa8000000..=0xa87fffff=>(&mut self.ram,physical-0x8000000),
            0xfd800000..=0xfd807fff=>(&mut self.scratch, addr-0xfd800000),
            0x8c000000..=0x8c7fffff|0xac000000..=0xac7fffff=>(&mut self.ram,physical-0xc000000),
            _=>return None,
        };
        region.get_mut(offset as usize..offset as usize+w as usize)
    }
}

/// SH-3 timer, clock, A/D and BCD registers sit elsewhere but keep their SH7305 layout.
fn sh3_alias(a:u32)->u32{
    match a {
        0xfffffec0..=0xfffffedf=>a-0xfffffec0+0xa413fec0,
        0xfffffe92=>0xa4490004,
        0xfffffe94..=0xfffffeb7=>a-0xfffffe94+0xa4490008,
        0xa4000080..=0xa400008f=>a-0xa4000080+0xa4610080,
        0xa44c0010..=0xa44c001f=>a-0xa44c0010+0xa4cb0010,
        0xa44c0030..=0xa44c003f=>a-0xa44c0030+ETMU[0],
        _=>a,
    }
}
impl Board{
    fn reg(&self,a:u32,n:u32)->u32{(0..n).fold(0,|v,i|(v<<8)|u32::from(self.regs.get(&(a+i)).copied().unwrap_or(0)))}
    fn set(&mut self,a:u32,n:u32,v:u32){for i in 0..n{self.regs.insert(a+i,(v>>(8*(n-1-i))) as u8);}}
    // R61524 behind the bus: PRDR bit 4 selects index (0) or data (1).
    fn lcd_write(&mut self,word:u16){
        if self.reg(0xa405013c,1)&0x10==0 {self.lcd_index=word;return}
        let i=usize::from(self.lcd_index&0x7ff);
        if i!=0x202 {
            self.lcd_regs[i]=word;
            match i {0x200=>self.lcd_x=word.into(),0x201=>self.lcd_y=word.into(),_=>()}
            return
        }
        let r=&self.lcd_regs;
        let (x,y)=(self.lcd_x,self.lcd_y);
        if let Some(p)=(x<WIDTH as u32&&y<HEIGHT as u32).then(||&mut self.frame[y as usize*WIDTH+x as usize]){*p=word}
        // Window: 0x210/0x211 columns, 0x212/0x213 rows; columns advance first.
        // shortcut: entry mode 0x003 and SS mirroring cancel on this panel and are not decoded.
        if x>=u32::from(r[0x211]) || x<u32::from(r[0x210]) {
            self.lcd_x=r[0x210].into();
            self.lcd_y=if y>=u32::from(r[0x213]) {self.frames+=1;r[0x212].into()} else {y+1};
        } else {self.lcd_x=x+1}
    }
    pub fn lcd_reg(&self,i:usize)->u16{self.lcd_regs[i]}
    fn lcd_read(&self)->u16{if self.lcd_index==0 {0x1524} else {self.lcd_regs[usize::from(self.lcd_index&0x7ff)]}}
    // SH7305 DMAC, auto-request channels completed instantly on enable.
    fn dma(&mut self)->Result<(),Error>{
        if self.reg(0xfe008060,2)&7!=1 {return Ok(())}
        for base in [0xfe008020,0xfe008030,0xfe008040,0xfe008050,0xfe008070,0xfe008080u32]{
            let chcr=self.reg(base+12,4);
            if chcr&3!=1 || (chcr>>8)&15!=4 {continue}
            let unit=match (chcr>>3)&3|(chcr>>18)&12 {0=>1,1=>2,2=>4,3=>16,4=>32,_=>continue};
            let map=|a:u32| if a<0x20000000 {a|0xa0000000} else {a};
            let (mut s,mut d)=(map(self.reg(base,4)),map(self.reg(base+4,4)));
            let step=|mode:u32,a:u32| match mode {1=>a.wrapping_add(unit),2=>a.wrapping_sub(unit),_=>a};
            let e=unit.min(4);let w=match e {1=>Width::Byte,2=>Width::Word,_=>Width::Long};
            for _ in 0..self.reg(base+8,4){
                for k in (0..unit).step_by(e as usize){let v=self.read(s+k,w)?;self.write(d+k,w,v)?;}
                s=step(chcr>>12&3,s);d=step(chcr>>14&3,d);
            }
            self.set(base,4,s);self.set(base+4,4,d);self.set(base+8,4,0);self.set(base+12,4,chcr|2);
        }
        Ok(())
    }
}
impl Board{
    // BCD unit at 0xa4cb0010: operands at +4/+8, result at +0xc. Command bit 0
    // adds (else subtracts), bit 1 chains the previous carry/borrow, bit 2
    // forces a carry/borrow of one (the divider uses 4 for exponent - 1).
    fn bcd(&mut self,cmd:u32){
        if cmd>7 {self.bcd_odd+=1; if std::env::var_os("COLOR_TRACE").is_some() {eprintln!("bcd command {cmd} a {:08x} b {:08x}",self.reg(0xa4cb0014,4),self.reg(0xa4cb0018,4))}}
        let carry=if cmd&4!=0 {1} else if cmd&2!=0 {self.bcd_carry} else {0};
        let (r,c)=bcd(self.reg(0xa4cb0014,4),self.reg(0xa4cb0018,4),cmd&1==0,carry);
        self.bcd_carry=c;
        self.set(0xa4cb001c,4,r);
        self.set(0xa4cb0010,2,cmd);
    }
    /// Press or release a key by its matrix code (column*10+row, as in the OS key codes).
    pub fn key(&mut self,code:u8,down:bool){
        let (row,col)=(usize::from(code%10),u32::from(code/10).saturating_sub(1));
        let bit=1u16<<(col+8*(row as u32&1));
        let k=&mut self.keys[(row>>1).min(5)];
        let old=*k;
        if down {*k|=bit} else {*k&=!bit}
        if *k!=old {self.key_status|=if down {0x0a} else {0x02}}
    }
    /// SH-3 port A: the columns of every key row pulled low through ports B (rows 0 to 7) and M.
    fn sh3_keys(&self)->u8{
        let mut down=0;
        for row in 0..10u32 {
            let (control,data,i)=if row<8 {(0xa4000102,0xa4000122,row)} else {(0xa4000118,0xa4000138,row-8)};
            if self.reg(control,2)>>(2*i)&3==1&&self.reg(data,1)>>i&1==0 {
                down|=(self.keys[row as usize/2]>>(8*(row&1))) as u8;
            }
        }
        !down
    }
    fn count_down(&mut self,tcnt:u32,tcor:u32,ticks:u64)->bool{
        let c=u64::from(self.reg(tcnt,4));
        if ticks<=c {self.set(tcnt,4,(c-ticks) as u32);return false}
        let period=u64::from(self.reg(tcor,4))+1;
        self.set(tcnt,4,(period-1-(ticks-c-1)%period) as u32);
        true
    }
    fn ticks(&mut self,i:usize,dt:u64,rate:u64)->u64{
        self.acc[i]+=dt*rate;let t=self.acc[i]/IPS;self.acc[i]%=IPS;t
    }
    /// Advance timers by `dt` cycles and return the highest pending unmasked interrupt.
    fn tick(&mut self,dt:u64)->Option<(u32,u32)>{
        self.clock+=dt;
        let tstr=self.reg(0xa4490004,1);
        for n in 0..3u32 {
            let base=0xa4490008+12*n;
            let tcr=self.reg(base+8,2);
            let div=[4,16,64,256,1024][(tcr&7).min(4) as usize];
            if tstr>>n&1==0 {continue}
            let t=self.ticks(n as usize,dt,PPHI/div);
            if self.count_down(base+4,base,t) {self.set(base+8,2,tcr|0x100)}
        }
        for (n,base) in ETMU.into_iter().enumerate() {
            if self.reg(base,1)&1==0 {continue}
            let t=self.ticks(3+n,dt,32768);
            if self.count_down(base+8,base+4,t) {let tcr=self.reg(base+12,1);self.set(base+12,1,tcr|2)}
        }
        let rcr2=self.reg(0xa413fede,1);
        let pes=rcr2>>4&7;
        if pes!=0 {
            // PES 1..7: 1/256, 1/64, 1/16, 1/4, 1/2, 1, 2 seconds.
            let hz=[0,256,64,16,4,2,1,0][pes as usize];
            let t=if hz==0 {self.ticks(9,dt,1)/2} else {self.ticks(9,dt,hz)};
            if t>0 {self.set(0xa413fede,1,rcr2|0x80)}
        }
        let mut pending=[false;12];
        for (n,p) in pending.iter_mut().enumerate().take(3) {let tcr=self.reg(0xa4490010+12*n as u32,2);*p=tcr&0x120==0x120}
        // Underflow is bit 1; its interrupt enable is bit 0 on SH-3 and bit 5 on SH7305.
        let etmu=if self.sh3 {3} else {0x22};
        for n in 0..6 {pending[3+n]=self.reg(ETMU[n]+12,1)&etmu==etmu}
        pending[9]=pes!=0&&self.reg(0xa413fede,1)&0x80!=0;
        pending[10]=self.key_status&self.key_enable!=0;
        pending[11]=self.reg(0xa4610088,2)&0xc000==0xc000; // A/D conversion end
        if self.sh3 {
            // INTEVT2, priority register and shift, pending source.
            // PINT0 to 7: any key in a driven row wakes the calculator through port A.
            pending[10]=!u32::from(self.sh3_keys())&self.reg(0xa4000014,2)&0xff!=0;
            const SH3:[(u32,u32,u32,usize);7]=[(0x700,0xa4000018,12,10),(0x400,0xfffffee2,12,0),(0x420,0xfffffee2,8,1),(0x440,0xfffffee2,4,2),
                (0x4a0,0xfffffee2,0,9),(0x980,0xa400001a,0,11),(0xf00,0xa4080000,0,3)];
            return SH3.into_iter().filter(|s|pending[s.3]).map(|s|((self.reg(s.1,2)>>s.2)&15,s.0)).filter(|l|l.0>0).max()
        }
        SOURCES.iter().zip(pending).filter(|(src,p)|*p&&self.imr[src.3]&src.4==0)
            .map(|(src,_)|((self.reg(src.1,2)>>src.2)&15,src.0)).filter(|l|l.0>0).max()
    }
}
fn flash_offset(a:u32)->Option<usize>{
    let p=(a&0x1fffffff) as usize;
    ((0x80000000..0xc0000000).contains(&a) && p<FLASH).then_some(p)
}
impl Board{
    // Spansion S29GL word-mode command set: program, buffered program, sector erase.
    fn flash_write(&mut self,i:usize,v:u16){
        if std::env::var_os("COLOR_TRACE").is_some(){eprintln!("flash {i:07x} {v:04x} state {}",self.flash_state)}
        let unlock=|i:usize,v:u16,a:usize,d:u16| i&0xffe==a&&v==d;
        self.flash_state=match (self.flash_state,v) {
            (_,0xf0)=>0,
            (0,_) if unlock(i,v,0xaaa,0xaa)=>1,
            (1,_) if unlock(i,v,0x554,0x55)=>2,
            (2,0xa0)=>3,
            (3,_)=>{let w=&mut self.flash[i..i+2];let old=u16::from_be_bytes([w[0],w[1]]);w.copy_from_slice(&(old&v).to_be_bytes());0}
            (2,0x80)=>4,
            (4,_) if unlock(i,v,0xaaa,0xaa)=>5,
            (5,_) if unlock(i,v,0x554,0x55)=>6,
            (6,0x30)=>{let s=i&!0x1ffff;self.flash[s..s+0x20000].fill(0xff);self.flash_busy=(self.clock+IPS/1000,0x08);0}
            (2,0x25)=>{self.flash_buf.clear();7}
            (7,n)=>{self.flash_left=i32::from(n)+1;8}
            (8,0x29) if self.flash_left<=0=>{
                for (i,v) in std::mem::take(&mut self.flash_buf){let w=&mut self.flash[i..i+2];let old=u16::from_be_bytes([w[0],w[1]]);w.copy_from_slice(&(old&v).to_be_bytes());}
                0
            }
            (8,_)=>{self.flash_buf.push((i,v));self.flash_left-=1;8}
            (2,0x90)=>9,
            (0,0x98)=>10,
            (9|10,_)=>self.flash_state,
            (s,_)=>{if std::env::var_os("COLOR_TRACE").is_some(){eprintln!("flash unknown in state {s}")};0}
        };
    }
}
fn decode(data:&[u8])->u32{data.iter().fold(0,|v,b|(v<<8)|u32::from(*b))}
impl Bus for Board{
    type Error=Error;
    fn read(&mut self,a:u32,w:Width)->Result<u32,Error>{
        if !a.is_multiple_of(w as u32){return Err(Error::Alignment(a))}
        let a=if self.sh3 {sh3_alias(a)} else {a};
        let flash=flash_offset(a);
        if let Some(i)=flash.filter(|_|self.flash_state<9&&self.clock>=self.flash_busy.0&&self.trace.is_none()) {
            return Ok(decode(&self.flash[i..i+w as usize]))
        }
        if let Some(data)=self.memory(a,w){return Ok(decode(data))}
        if let Some(i)=flash {
            // S29GL256 autoselect (state 9) and CFI (state 10) words.
            if self.flash_state>=9 {
                let word=i>>1&0xff;
                let v=if self.flash_state==9 {match word {0=>1,1=>0x227e,0xe=>0x2222,0xf=>0x2201,_=>0}}
                    else {match word {0x10=>0x51,0x11=>0x52,0x12=>0x59,0x13=>2,0x15=>0x40,0x27=>0x19,0x28=>2,0x2a=>5,0x2c=>1,0x2d=>0xff,0x2e=>0,0x2f=>0,0x30=>2,_=>0}};
                return Ok(v)
            }
            if self.trace.is_some_and(|(s,e)|(s..=e).contains(&a)) {eprintln!("R {a:08x} {}",w as u8)}
            // A sector erase reports busy status (DQ6 toggles, DQ3 set) for 1 ms; programs finish at once.
            if self.clock<self.flash_busy.0 {
                self.flash_busy.1^=0x40;
                return Ok(u32::from(self.flash_busy.1))
            }
            return Ok(decode(&self.flash[i..i+w as usize]))
        }
        if let Some(m)=self.mono.as_mut().filter(|_|(0xb4000000..0xb4020000).contains(&a)) {return Ok(m.read(a).into())}
        if (0xb4000000..0xb4010000).contains(&a) {return Ok(self.lcd_read().into())}
        match a {
            0xa44b0000..=0xa44b000b=>{let k=self.keys[(a as usize-0xa44b0000)/2];return Ok(if w==Width::Byte {u32::from(k.to_be_bytes()[(a&1) as usize])} else {u32::from(k)})}
            // Port that selects the GII OS updater instead of a normal start when bit 0 is clear.
            0xa405013a if self.mono.as_ref().is_some_and(|m|m.gii)=>return Ok(1),
            0xa4610080..=0xa4610087=>return Ok(0xffc0), // full-scale battery reading
            // Power good: bit 7, or on the fx-9860GII boards bit 2 with bit 7 clear.
            0xa4000128 if self.sh3=>return Ok(if self.flash[0x300]&127==0x34 {4} else {0x80}),
            0xa4000120 if self.sh3=>return Ok(self.sh3_keys().into()),
            0xa44b0014=>return Ok(u32::from(self.key_enable)<<8|u32::from(self.key_status)),
            0xa4080080..=0xa40800b3 if a&3==0=>{let v=u32::from(self.imr[(a as usize-0xa4080080)/4]);return Ok(if w==Width::Byte{v}else{v<<8})}
            _=>(),
        }
        // shortcut: the six-bit counter advances per read until clock timing is measured.
        if a==0xa413fec0 && w==Width::Byte {
            // The SH-3 R64CNT counts seven bits.
            self.counter=(self.counter+1)&if self.sh3 {127} else {63};
            return Ok(self.counter.into())
        }
        // shortcut: complete compare on the first poll, pending calibrated peripheral clocks.
        if a==0xa44a0060 && self.regs.get(&0xa44a0001).is_some_and(|b|b&32!=0){
            self.regs.insert(a,0x80);
        }
        // SH-3 watchdog as a delay: the overflow flag is set as soon as the timer runs.
        if self.sh3&&a==0xffffff86&&w==Width::Byte {let v=self.reg(a,1);return Ok(if v&0x80!=0 {v|8} else {v})}
        if let Some(log)=&mut self.io_log {*log.entry(a).or_default()+=1}
        if self.trace.is_some_and(|(s,e)|(s..=e).contains(&a)) {eprintln!("R {a:08x} {}",w as u8)}
        let mut v=0;
        for i in 0..w as u32{
            let b=match self.regs.get(&(a+i)){
                Some(b)=>*b,
                None=>match a {
                    0xa4000000..=0xa4ffffff|0xfe000000..=0xffffffff|0xf0000000..=0xf7ffffff=>0,
                    _=>return Err(Error::Read(a,w)),
                }
            };
            v=(v<<8)|u32::from(b);
        }
        Ok(v)
    }
    fn write(&mut self,a:u32,w:Width,v:u32)->Result<(),Error>{
        if !a.is_multiple_of(w as u32){return Err(Error::Alignment(a))}
        let a=if self.sh3 {sh3_alias(a)} else {a};
        let bytes=&v.to_be_bytes()[4-w as usize..];
        if let Some(data)=self.memory(a,w){data.copy_from_slice(bytes);return Ok(())}
        if let Some(i)=flash_offset(a) {self.flash_write(i,v as u16);return Ok(())}
        // The watchdog takes a password byte with the value.
        if self.sh3&&matches!(a,0xffffff84|0xffffff86)&&w==Width::Word {self.set(a,1,v&0xff);return Ok(())}
        match a {
            // shortcut: A/D conversions finish at once; the battery check is assumed to pass.
            0xa4610088 if v&0x2000!=0=>{self.set(a,2,(v&!0x2000)|0x8000);return Ok(())}
            0xa4cb0010=>{self.bcd(v);return Ok(())}
            0xa44b0014=>{self.key_enable=(v>>8) as u8;self.key_status&=!(v as u8);return Ok(())}
            0xa4080080..=0xa40800f3 if a&3==0=>{
                let i=(a as usize-0xa4080080)/4;let b=if w==Width::Byte{v as u8}else{(v>>8) as u8};
                if i<16 {self.imr[i]|=b} else if i-16<13 {self.imr[i-16]&=!b}
                return Ok(())
            }
            _=>(),
        }
        if let Some(m)=self.mono.as_mut().filter(|_|(0xb4000000..0xb4020000).contains(&a)) {m.write(a,v as u8);return Ok(())}
        if (0xb4000000..0xb4010000).contains(&a) {
            if w==Width::Long {self.lcd_write((v>>16) as u16);}
            self.lcd_write(v as u16);
            return Ok(())
        }
        match a {
            0xa4000000..=0xa4ffffff|0xfe000000..=0xffffffff=>(),
            0xf0000000..=0xf7ffffff=>return Ok(()), // cache and TLB arrays: no cache is modelled
            _=>return Err(Error::Write(a,w,v))
        }
        if self.trace.is_some_and(|(s,e)|(s..=e).contains(&a)) {eprintln!("W {a:08x} {} {v:x}",w as u8)}
        self.writes+=1;
        for (i,b) in bytes.iter().enumerate(){self.regs.insert(a+i as u32,*b);}
        // The SH-3 handler reads the interrupt code from INTEVT2.
        if self.sh3&&a==0xffffffd8 {self.set(0xa4000000,4,v)}
        if (0xfe008020..0xfe008090).contains(&a) {self.dma()?}
        Ok(())
    }
}

pub struct Machine{pub cpu:Cpu,pub board:Board,
    /// Diagnostic: recent program counters, when enabled.
    pub trail:Option<std::collections::VecDeque<u32>>,
    /// Diagnostic: executed opcode classes (register fields masked), when enabled.
    pub ops:Option<std::collections::HashMap<u16,u64>>,
    booted:bool}
/// Size of an update payload prefix: boot block followed by the OS segment.
pub const PAYLOAD:usize=0xb60000;
/// Size of an fx-9860GIII series payload: 64 KiB boot block followed by the OS segment.
pub const GIII_PAYLOAD:usize=0x3b0000;
/// Sizes of fx-9860GII series payloads, laid out like the GIII ones: OS 2.08 and later, OS 2.04.
pub const GII_PAYLOADS:[usize;2]=[0x270000,0x400000];
/// fx-9860G and fx-9860GII series boards.
pub const GII_BOARDS:[&str;14]=["80005D7C","365E","493A","493B","495A","495B","495E","497A","497B","498A","499A","499B","499E","802A"];
/// The boards with an SH-3: fx-9860G (80005D7C, stored as a number), GRAPH 85 SD (365E) and the first
/// fx-9860GII series. The others have an SH7305.
fn sh3(board:&str)->bool{matches!(board,"80005D7C"|"365E")||board.starts_with("49")&&board<"497"}
/// Board and OS version of a payload, such as `("810A", "03.80.0010")`.
pub fn identify(image:&[u8])->Option<(String,&str)>{
    let gii=GII_PAYLOADS.contains(&image.len());
    let os=match image.len() {PAYLOAD=>0x20000,GIII_PAYLOAD=>0x10000,_ if gii=>0x10000,_=>return None};
    if &image[os..os+8]!=b"CASIOWIN" {return None}
    // The 837A, 838A and GII A payloads set bit 7 of the first character.
    let board:String=image[0x300..0x304].iter().map(|b|(b&0x7f) as char).collect();
    let board=if image[0x300..0x304]==[0x80,0,0x5d,0x7c] {"80005D7C".to_string()} else {board.trim_end_matches('\0').to_string()};
    if (image.len()==GIII_PAYLOAD)!=matches!(&*board,"835A"|"837A"|"838A")||gii!=GII_BOARDS.contains(&&*board) {return None}
    Some((board,std::str::from_utf8(&image[os+32..os+42]).ok()?))
}
impl Machine{
    /// Start from a payload (boot block + OS, [`PAYLOAD`] bytes) at the reset
    /// vector, or from a bare OS segment at its entry point.
    pub fn new(image:&[u8])->Result<Self,Error>{
        let gii=GII_PAYLOADS.contains(&image.len());
        if gii||image.len()==GIII_PAYLOAD {
            let (name,_)=identify(image).ok_or(Error::InvalidImage)?;
            let mut flash=vec![0xff;FLASH];flash[..image.len()].copy_from_slice(image);
            // The update leaves the factory's product ID area erased, and an OS that finds it
            // erased starts the factory diagnostic menu instead of the MAIN MENU.
            flash[0xffd0..0xffd8].copy_from_slice(b"CalcRev ");
            let mut board=Board::with_flash(flash,Some(Mono{gii,reg:0,x:0,y:0,ram:[0;32*128]}));
            let mut cpu=Cpu::new(0xa0000000);cpu.sh3=sh3(&name);board.sh3=cpu.sh3;
            // SH-3 has no interrupt mask registers, only priorities.
            if cpu.sh3 {board.imr=[0;13]}
            return Ok(Self{cpu,board,trail:None,ops:None,booted:true})
        }
        if image.len()==PAYLOAD {Self::with_boot(&image[BASE as usize..],Some(&image[..BASE as usize]))}
        else {Self::with_boot(image,None)}
    }
    pub fn with_boot(rom:&[u8],boot:Option<&[u8]>)->Result<Self,Error>{
        Ok(Self{cpu:Cpu::new(if boot.is_some() {0xa0000000} else {ENTRY}),board:Board::new(rom,boot)?,trail:None,ops:None,booted:boot.is_some()})
    }
    /// Hardware family from the boot block identifier at 0x300 ("755", "810" or "875").
    pub fn hardware(&self)->&str{std::str::from_utf8(&self.board.flash[0x300..0x303]).unwrap_or("")}
    pub fn key(&mut self,code:u8,down:bool){self.board.key(code,down)}
    /// The 396x224 RGB565 panel, row-major.
    pub fn frame(&self)->&[u16]{&self.board.frame}
    /// The 128x64 panel of the fx-9860GII and GIII series, one byte per pixel, 255 is ink.
    pub fn mono_frame(&self)->Option<Vec<u8>>{
        let ram=&self.board.mono.as_ref()?.ram;
        Some((0..128*64).map(|i|if ram[i/128*32+4+i%128/8]&(0x80>>(i%8))!=0 {255} else {0}).collect())
    }
    /// Restart from the reset vector, as the RESTART button does: RAM and
    /// peripherals clear, flash (storage memory) and the panel keep their state.
    pub fn restart(&mut self){
        if !self.booted {self.reset();return}
        let sh3=self.cpu.sh3;self.cpu=Cpu::new(0xa0000000);self.cpu.sh3=sh3;
        let b=&mut self.board;
        b.regs.clear();b.ram.fill(0);b.scratch.fill(0);b.xy.fill(0);b.imr=[if sh3 {0} else {0xff};13];b.keys=[0;6];b.key_status=0;b.key_enable=0;b.flash_state=0;
    }
    // shortcut: without a boot block, a jump to the reset vector warm-starts the OS entry.
    fn reset(&mut self){
        self.cpu=Cpu::new(ENTRY);
        let b=&mut self.board;
        b.regs.clear();b.ram.fill(0);b.scratch.fill(0);b.xy.fill(0);b.imr=[0xff;13];b.key_status=0;b.key_enable=0;b.flash_state=0;
        b.resets+=1;
    }
    /// Run for `cycles` of guest time. A sleeping CPU skips ahead in 1 ms slices.
    pub fn run(&mut self,cycles:u64)->Result<(),Fault<Error>>{
        let end=self.board.clock+cycles;
        while self.board.clock<end {
            let dt=if self.cpu.sleeping {(IPS/1000).min(end-self.board.clock)} else {
                let mut n=0;
                while n<256.min(end-self.board.clock) {
                    if self.cpu.pc&0x1fffffff==0 && !self.booted {self.reset()}
                    if let Some(t)=&mut self.trail {if t.len()==4096 {t.pop_front();} t.push_back(self.cpu.pc);}
                    if let Some(ops)=&mut self.ops {
                        let op=self.board.read(self.cpu.pc,Width::Word).unwrap_or(0) as u16;
                        let class=match op>>12 {0x0|0x4=>op&0xf0ff,0x2|0x3|0x6=>op&0xf00f,0x8|0xc=>op&0xff00,_=>op&0xf000};
                        *ops.entry(class).or_default()+=1;
                    }
                    self.cpu.step(&mut self.board)?;n+=1;if self.cpu.sleeping {break}
                }
                n
            };
            if let Some((level,code))=self.board.tick(dt) {
                self.cpu.interrupt(&mut self.board,level,code).map_err(Fault::Bus)?;
            }
        }
        Ok(())
    }
    /// Run up to `guest` of guest time, stopping early once `host` has elapsed.
    pub fn run_for(&mut self,guest:std::time::Duration,host:std::time::Duration)->Result<(),Fault<Error>>{
        let start=std::time::Instant::now();
        let mut left=(guest.as_secs_f64()*IPS as f64) as u64;
        while left>0 && start.elapsed()<host {
            let n=left.min(IPS/500);
            self.run(n)?;left-=n;
        }
        Ok(())
    }
}

impl Default for Mono {
    fn default() -> Self {
        Self {
            gii: false,
            reg: 0,
            x: 0,
            y: 0,
            ram: [0; 32 * 128],
        }
    }
}
state::state!(Mono { reg, x, y, ram } skip { gii });
state::state!(Board {
    mono, flash, flash_state, flash_busy, flash_buf, flash_left, ram, scratch, xy, video, regs,
    counter, writes, lcd_index, lcd_regs, lcd_x, lcd_y, frame, frames, clock, acc, imr, keys,
    key_status, key_enable, resets, bcd_carry, bcd_odd,
} skip { io_log, trace, sh3 });
state::state!(Machine { cpu, board } skip { trail, ops, booted });

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn rejects_truncated_header(){assert!(matches!(Machine::new(b"CASIOWIN"),Err(Error::InvalidImage)))}
    #[test] fn rejects_unknown_giii_board(){
        let mut image=vec![0xff;GIII_PAYLOAD];
        image[0x10000..0x10008].copy_from_slice(b"CASIOWIN");image[0x10020..0x1002a].copy_from_slice(b"03.71.0000");
        assert!(matches!(Machine::new(&image),Err(Error::InvalidImage)));
        image[0x300..0x304].copy_from_slice(b"\xb837A");
        assert_eq!(identify(&image),Some(("837A".into(),"03.71.0000")));
        let mut m=Machine::new(&image).unwrap();
        // Row 1, first visible byte.
        for (a,v) in [(0,8),(1,0x81),(0,8),(1,4),(0,10),(1,0x80)] {m.board.write(0xb4000000+a*0x10000,Width::Byte,v).unwrap();}
        assert_eq!(m.mono_frame().unwrap().iter().position(|p|*p!=0),Some(128));
    }
    #[test] fn accepts_only_known_gii_boards(){
        let mut image=vec![0xff;GII_PAYLOADS[0]];
        image[0x10000..0x10008].copy_from_slice(b"CASIOWIN");image[0x10020..0x1002a].copy_from_slice(b"02.09.0000");
        for board in [b"492A",b"835A"] {image[0x300..0x304].copy_from_slice(board);assert!(matches!(Machine::new(&image),Err(Error::InvalidImage)));}
        image[0x300..0x304].copy_from_slice(b"\xb499A");
        assert_eq!(identify(&image),Some(("499A".into(),"02.09.0000")));
        let mut m=Machine::new(&image).unwrap();
        // Row 1, second visible byte.
        for (a,v) in [(0,4),(1,0xc1),(1,1),(0,7),(1,0x80)] {m.board.write(0xb4000000+a*0x10000,Width::Byte,v).unwrap();}
        assert_eq!(m.mono_frame().unwrap().iter().position(|p|*p!=0),Some(136));
    }

    const SECOND:u64=IPS;
    fn idle(m:&mut Machine,limit:u64)->u64{
        let mut t=0;
        while t<limit {
            m.run(SECOND/10).unwrap_or_else(|e|panic!("fault at {:08x}: {e:x?}",m.cpu.pc));t+=SECOND/10;
            if m.cpu.sleeping && m.frame().iter().any(|p|*p!=0xffff&&*p!=0) {return t}
        }
        panic!("no idle frame in {limit} cycles, pc {:08x}",m.cpu.pc)
    }
    fn press(m:&mut Machine,code:u8)->bool{
        let before=m.frame().to_vec();
        m.key(code,true);m.run(SECOND/20).unwrap();m.key(code,false);
        m.run(SECOND).unwrap_or_else(|e|panic!("fault at {:08x}: {e:x?}",m.cpu.pc));
        before!=m.frame()
    }

    /// Pixel blocks of the right-aligned calculation result lines (between the
    /// status bar and the function-key bar, left of the scroll bar).
    fn results(frame:&[u16])->Vec<Vec<u16>>{
        let row=|y:usize|&frame[y*WIDTH+256..y*WIDTH+382];
        let mut out=Vec::new();let mut cur:Vec<u16>=Vec::new();
        for y in 25..190 {
            if row(y).iter().any(|p|*p!=0xffff) {cur.extend(row(y))} else if !cur.is_empty() {out.push(std::mem::take(&mut cur))}
        }
        out
    }

    /// Every color image boots through its boot block to a non-blank idle frame;
    /// each image answers setup keys and opens its calculation app.
    #[test] fn color_images(){
        let mut images:Vec<_>=std::fs::read_dir("../../roms").unwrap().map(|f|f.unwrap().path().join("guest.bin")).filter(|p|p.metadata().is_ok_and(|m|m.len() as usize==PAYLOAD)).collect();
        images.sort();
        assert_eq!(images.len(),40);
        std::thread::scope(|s|for path in &images {s.spawn(move||{
            let mut m=Machine::new(&std::fs::read(path).unwrap()).unwrap();
            let name=path.display();
            idle(&mut m,30*SECOND);
            assert!(m.board.frames>0,"{name}: no LCD transfer");
            let cg100=m.hardware()=="875";
            let (setup,enter,home):(&[u8],_,_)=if cg100 {
                // OK, English, three Next presses, alkaline, confirm, finish.
                (&[48,72,39,39,39,48,48,39],48,69)
            } else {
                (&[29,29,29,79,79,29],31,48)
            };
            // Setup: language, display, power (Next = F6), battery (F1 select, F1 confirm, F6 finish).
            for (k,&code) in setup.iter().enumerate() {assert!(press(&mut m,code),"{name}: setup key {k} ({code}) left the frame unchanged");}
            let menu=m.frame().to_vec();
            assert!(press(&mut m,enter),"{name}: enter calculation");
            // 3 = 1+2 != 2+2: compare the right-aligned result glyphs.
            for code in [52,31,72,42,62,31,62,42,62,31] {assert!(press(&mut m,code),"{name}: calculation key {code}");}
            let r=results(m.frame());
            assert_eq!(r.len(),3,"{name}: three result lines");
            assert!(r[0]==r[1]&&r[1]!=r[2],"{name}: 3, 1+2 and 2+2 results");
            assert!(press(&mut m,home),"{name}: return to menu");
            assert_eq!(menu,m.frame(),"{name}: MENU returns to the same MAIN MENU frame");
            println!("{name}: setup, MAIN MENU, calculation arithmetic and MENU verified");
        });});
    }

    /// Every fx-9860GIII and GII series payload reaches the MAIN MENU, opens Run-Matrix
    /// and calculates with typed keys. 3 = 1+2 != 2+2 compares the result glyphs.
    #[test] fn giii_images(){mono_images(18,&[GIII_PAYLOAD])}
    #[test] fn gii_images(){mono_images(25,&GII_PAYLOADS)}
    fn mono_images(count:usize,sizes:&[usize]){
        let mut images:Vec<_>=std::fs::read_dir("../../roms").unwrap().map(|f|f.unwrap().path().join("guest.bin")).filter(|p|p.metadata().is_ok_and(|m|sizes.contains(&(m.len() as usize)))&&identify(&std::fs::read(p).unwrap()).is_some()).collect();
        images.sort();
        assert_eq!(images.len(),count);
        let next=std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s|for _ in 0..4 {s.spawn(||while let Some(path)=images.get(next.fetch_add(1,std::sync::atomic::Ordering::Relaxed)) {
            let image=std::fs::read(path).unwrap();
            let (board,version)=identify(&image).unwrap();
            let name=format!("{board} OS {version}");
            let start=||{let mut m=Machine::new(&image).unwrap();m.run(6*SECOND).unwrap();assert!(m.cpu.sleeping,"{name}");m};
            let press=|m:&mut Machine,keys:&[u8]|for &k in keys {
                let before=m.mono_frame();
                m.key(k,true);m.run(SECOND/10).unwrap();m.key(k,false);m.run(SECOND).unwrap();
                assert_ne!(before,m.mono_frame(),"{name}: key {k}");
            };
            let mut m=start();
            // Most versions find the storage memory erased and ask first: initialize, then MENU.
            if matches!(version,"02.01.0000"|"02.08.0000"|"02.09.0000"|"02.11.0000") {press(&mut m,&[29,48]);}
            let menu=m.mono_frame().unwrap();
            press(&mut m,&[31]);
            // Results are right aligned: compare the last 16 pixel columns, line by line.
            let mut results=|keys:&[u8]|{
                let before=m.mono_frame().unwrap();press(&mut m,keys);let now=m.mono_frame().unwrap();
                let mut rows:Vec<Vec<u8>>=(0..56).filter(|y|before[y*128..][..128]!=now[y*128..][..128]).map(|y|now[y*128+108..][..20].to_vec()).filter(|r|r.contains(&255)).collect();
                rows.dedup();rows
            };
            let three=results(&[52,31]);let sum=results(&[72,42,62,31]);let four=results(&[62,42,62,31]);
            assert!(!three.is_empty()&&three==sum,"{name}: 3 and 1+2");
            assert_ne!(sum,four,"{name}: 1+2 and 2+2");
            press(&mut m,&[48]);
            assert_eq!(menu,m.mono_frame().unwrap(),"{name}: MENU returns to the MAIN MENU");
            println!("{name}: MAIN MENU, arithmetic and MENU verified");
        });});
    }
}
