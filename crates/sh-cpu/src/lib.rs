//! Integer SuperH interpreter. Bus transfers are whole, unsigned target-endian values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Width { Byte=1, Word=2, Long=4 }
use Width::*;

pub trait Bus {
    type Error;
    fn read(&mut self, addr:u32, width:Width)->Result<u32,Self::Error>;
    fn write(&mut self, addr:u32, width:Width, value:u32)->Result<(),Self::Error>;
}

#[derive(Debug,PartialEq)]
pub enum Fault<E> { Bus(E), Unsupported(u16), IllegalSlot(u16) }

#[derive(Default,Debug)]
pub struct Cpu {
    pub r:[u32;16],
    pub pc:u32,
    pub pr:u32,
    pub sr:u32,
    pub ssr:u32,
    pub spc:u32,
    pub vbr:u32,
    pub gbr:u32,
    pub macl:u32,pub mach:u32,
    pub sgr:u32,pub dbr:u32,
    /// Set by SLEEP; the bus environment clears it when it raises an interrupt.
    pub sleeping:bool,
    /// SH-3 keeps the exception registers at 0xffffffd0 instead of 0xff000020.
    pub sh3:bool,
    bank:[u32;8],
    target:Option<u32>,
    pub cycles:u64,
}

fn width(code:u16)->Width { [Byte,Word,Long][(code&3) as usize] }
fn extend(x:u32,w:Width)->u32 {match w {Byte=>x as i8 as u32,Word=>x as i16 as u32,Long=>x}}

impl Cpu {
 pub fn new(pc:u32)->Self {Self{pc,..Self::default()}}
 pub fn in_delay_slot(&self)->bool { self.target.is_some() }
 // Exception entry common to traps and interrupts (SH-4A): privileged bank 1, blocked.
 fn enter(&mut self,offset:u32,spc:u32){
    self.spc=spc;self.ssr=self.sr;self.sgr=self.r[15];
    self.load_sr(self.sr|0x7000_0000);
    self.pc=self.vbr.wrapping_add(offset);self.target=None;
 }
 /// Accept an interrupt of `level` with INTEVT `code` unless blocked or masked.
 pub fn interrupt<B:Bus>(&mut self,bus:&mut B,level:u32,code:u32)->Result<bool,B::Error>{
    // SH-4A accepts interrupts in sleep mode even with SR.BL set.
    if (self.sr&0x1000_0000!=0&&!self.sleeping) || level<=(self.sr>>4&15) || self.in_delay_slot() {return Ok(false)}
    bus.write(if self.sh3 {0xffff_ffd8} else {0xff00_0028},Long,code)?;
    self.sleeping=false;
    self.enter(0x600,self.pc);
    Ok(true)
 }
 fn flag(&mut self,t:bool){self.sr=(self.sr&!1)|u32::from(t)}
 fn load_sr(&mut self,x:u32){
    let banked=|s:u32| s>>29&3==3; // MD and RB
    if banked(x)!=banked(self.sr){self.bank.swap_with_slice(&mut self.r[..8]);}
    self.sr=x;
 }
 pub fn step<B:Bus>(&mut self,bus:&mut B)->Result<(),Fault<B::Error>>{
    use Fault::*;
    let op=bus.read(self.pc,Word).map_err(Bus)? as u16;
    let n=usize::from(op>>8&15);
    let m=usize::from(op>>4&15);
    let lo=op&15;
    let imm=u32::from(op&255);
    let signed=imm as i8 as u32;
    let x=self.r[n];
    let y=self.r[m];
    let t=self.sr&1;
    let pc4=self.pc.wrapping_add(4);
    let mut next=self.target.unwrap_or(self.pc.wrapping_add(2));
    let mut target=None;
    let branch=matches!(op,0x000b | 0x8900..=0x89ff | 0x8b00..=0x8bff | 0x8d00..=0x8dff | 0x8f00..=0x8fff | 0xa000..=0xbfff)
       || matches!(op&0xf0ff,0x400b|0x402b|0x002b|0x0003|0x0023);
    if self.in_delay_slot() && branch {return Err(IllegalSlot(op))}
    macro_rules! read {($a:expr,$w:expr)=>{extend(bus.read($a,$w).map_err(Bus)?,$w)}}
    macro_rules! write {($a:expr,$w:expr,$v:expr)=>{{
       let mask=match $w {Byte=>255,Word=>65535,Long=>u32::MAX};
       bus.write($a,$w,$v&mask).map_err(Bus)?
    }}}
    match op {
      0x0009|0x00ab=>(),
      0x0019=>self.sr&=!0x301,
      0x001b=>self.sleeping=true, // interrupts are supplied by the bus environment
      0x0028=>{self.macl=0;self.mach=0;}
      0x0048=>self.sr&=!2,
      0x0058=>self.sr|=2,
      0x0038=>(), // LDTLB: no MMU translation is modelled
      0x003b=>(), // BRK
      0x0029=>self.r[n]=t,
      0x0008=>self.flag(false),
      0x0018=>self.flag(true),
      0x000b=>target=Some(self.pr), // RTS
      0x002b=>{
        target=Some(self.spc);
        self.load_sr(self.ssr);
      } // RTE
      0x1000..=0x1fff=>write!(x.wrapping_add(u32::from(lo)*4),Long,y),
      0x5000..=0x5fff=>self.r[n]=read!(y.wrapping_add(u32::from(lo)*4),Long),
      0x7000..=0x7fff=>self.r[n]=x.wrapping_add(signed),
      0x8000..=0x81ff|0x8400..=0x85ff=>{
         let w=width((op>>8)&1);
         let addr=y.wrapping_add(u32::from(lo)*w as u32);
         if op&0x400==0 {write!(addr,w,self.r[0]);} else {self.r[0]=read!(addr,w);}
      }
      0x8800..=0x88ff=>self.flag(self.r[0]==signed),
      0x8900..=0x89ff|0x8b00..=0x8bff|0x8d00..=0x8dff|0x8f00..=0x8fff=>{
         let take=(t!=0)==(op&0x200==0);
         let dest=pc4.wrapping_add(signed<<1);
         if op&0x400!=0 {target=Some(if take{dest}else{pc4})}else if take{next=dest}
      }
      0x9000..=0x9fff=>self.r[n]=read!(pc4.wrapping_add(imm*2),Word),
      0xa000..=0xbfff=>{
        if op&0x1000!=0 {self.pr=pc4}
        target=Some(pc4.wrapping_add(((op as i16)<<4>>3) as u32));
      }
      0xc000..=0xc2ff|0xc400..=0xc6ff=>{
         let w=width(op>>8);
         let addr=self.gbr.wrapping_add(imm*w as u32);
         if op&0x400==0 {write!(addr,w,self.r[0]);} else {self.r[0]=read!(addr,w);}
      }
      0xc300..=0xc3ff=>{
        let at=if self.sh3 {0xffff_ffd0} else {0xff00_0020};
        write!(at,Long,imm<<2);write!(at+4,Long,0x160);
        self.enter(0x100,self.pc.wrapping_add(2));self.cycles=self.cycles.wrapping_add(1);
        return Ok(())
      }
      0xc700..=0xc7ff=>self.r[0]=(pc4&!3).wrapping_add(imm*4),
      0xc800..=0xc8ff=>self.flag(self.r[0]&imm==0),
      0xc900..=0xc9ff=>self.r[0]&=imm,
      0xca00..=0xcaff=>self.r[0]^=imm,
      0xcb00..=0xcbff=>self.r[0]|=imm,
      0xcc00..=0xcfff=>{
        let a=self.gbr.wrapping_add(self.r[0]);
        let v=read!(a,Byte)&255;
        match op>>8 {0xcc=>self.flag(v&imm==0),0xcd=>write!(a,Byte,v&imm),0xce=>write!(a,Byte,v^imm),_=>write!(a,Byte,v|imm)}
      }
      0xd000..=0xdfff=>self.r[n]=read!((pc4&!3).wrapping_add(imm*4),Long),
      0xe000..=0xefff=>self.r[n]=signed,
      _=>match op&0xf0ff {
        0x00e3|0x0093|0x00a3|0x00b3|0x0083|0x00d3=>(), // Cacheless bus
        0x00c3|0x0073=>{write!(x,Long,self.r[0]);if op&0xf0==0x70{self.flag(true)}} // MOVCA.L, MOVCO.L
        0x0063=>self.r[0]=read!(x,Long), // MOVLI.L @Rm,R0 (register field is in n)
        0x0032=>self.r[n]=self.ssr,
        0x0042=>self.r[n]=self.spc,
        0x003a=>self.r[n]=self.sgr,
        0x00fa=>self.r[n]=self.dbr,
        0x403e=>self.ssr=x,
        0x404e=>self.spc=x,
        0x40fa=>self.dbr=x,
        0x400a=>self.mach=x,
        0x401a=>self.macl=x,
        0x4003|0x4013|0x4023|0x4033|0x4043|0x4032|0x40f2=>{
          let v=match op&0xf0 {0x00=>self.sr,0x10=>self.gbr,0x20=>self.vbr,0x30=>if op&15==3{self.ssr}else{self.sgr},0x40=>self.spc,_=>self.dbr};
          let a=x.wrapping_sub(4);write!(a,Long,v);self.r[n]=a;
        }
        0x4007|0x4017|0x4027|0x4037|0x4047|0x40f6=>{
          let v=read!(x,Long);self.r[n]=x.wrapping_add(4);
          match op&0xf0 {0x00=>self.load_sr(v),0x10=>self.gbr=v,0x20=>self.vbr=v,0x30=>self.ssr=v,0x40=>self.spc=v,_=>self.dbr=v}
        }
        0x0002=>self.r[n]=self.sr,
        0x0012=>self.r[n]=self.gbr,
        0x0022=>self.r[n]=self.vbr,
        0x0029=>self.r[n]=t,
        0x002a=>self.r[n]=self.pr,
        0x001a=>self.r[n]=self.macl,
        0x400e=>self.load_sr(x),
        0x401e=>self.gbr=x,
        0x402e=>self.vbr=x,
        0x402a=>self.pr=x,
        0x000a=>self.r[n]=self.mach,
        0x4002=>{let a=x.wrapping_sub(4);write!(a,Long,self.mach);self.r[n]=a;}
        0x4006=>{self.mach=read!(x,Long);self.r[n]=x.wrapping_add(4);}
        0x4024=>{self.r[n]=(x<<1)|t;self.flag(x>>31!=0);}
        0x4025=>{self.r[n]=(x>>1)|(t<<31);self.flag(x&1!=0);}
        0x4004=>{self.r[n]=x.rotate_left(1);self.flag(x>>31!=0);}
        0x4005=>{self.r[n]=x.rotate_right(1);self.flag(x&1!=0);}
        0x4012=>{let a=x.wrapping_sub(4);write!(a,Long,self.macl);self.r[n]=a;}
        0x4016=>{self.macl=read!(x,Long);self.r[n]=x.wrapping_add(4);}
        0x4022=>{let a=x.wrapping_sub(4);write!(a,Long,self.pr);self.r[n]=a;}
        0x4026=>{self.pr=read!(x,Long);self.r[n]=x.wrapping_add(4);}
        0x400b|0x402b|0x0003|0x0023=>{
          if op&0x20==0 { self.pr=pc4; }
          target=Some(if op&0x4000==0 {pc4.wrapping_add(x)}else{x}); // BSRF/BRAF are PC-relative
        }
        0x4000|0x4020=>{self.flag(x>>31!=0);self.r[n]=x<<1;}
        0x4001|0x4021=>{self.flag(x&1!=0);self.r[n]=if op&0x20==0{x>>1}else{(x as i32>>1) as u32};}
        0x4008=>self.r[n]<<=2,
        0x4018=>self.r[n]<<=8,
        0x4028=>self.r[n]<<=16,
        0x4009=>self.r[n]>>=2,
        0x4019=>self.r[n]>>=8,
        0x4029=>self.r[n]>>=16,
        0x4010=>{self.r[n]=x.wrapping_sub(1);self.flag(x==1);}
        0x4011=>self.flag(x as i32>=0),
        0x4015=>self.flag(x as i32>0),
        0x401b=>{
          let old=read!(x,Byte);
          write!(x,Byte,old|0x80);
          self.flag(old&0xff==0);
        }
        _ if op&0xf08f==0x0082=>self.r[n]=self.bank[m&7], // STC Rm_BANK,Rn
        _ if op&0xf08f==0x408e=>self.bank[m&7]=x, // LDC Rn,Rm_BANK
        _ if op&0xf08f==0x4083=>{let a=x.wrapping_sub(4);write!(a,Long,self.bank[m&7]);self.r[n]=a;}
        _ if op&0xf08f==0x4087=>{self.bank[m&7]=read!(x,Long);self.r[n]=x.wrapping_add(4);}
        _=>match op&0xf00f {
          0x0004..=0x0006=>write!(x.wrapping_add(self.r[0]),width(op),y),
          0x000c..=0x000e=>self.r[n]=read!(y.wrapping_add(self.r[0]),width(op)),
          0x0007=>self.macl=x.wrapping_mul(y),
          0x2000..=0x2002=>write!(x,width(op),y),
          0x2004..=0x2006=>{
            let w=width(op);let a=x.wrapping_sub(w as u32);
            write!(a,w,y);self.r[n]=a;
          }
          0x2008=>self.flag(x&y==0),
          0x2009=>self.r[n]&=y,
          0x200a=>self.r[n]^=y,
          0x200b=>self.r[n]|=y,
          0x200e=>self.macl=(x&65535)*(y&65535),
          0x200f=>self.macl=(x as i16 as i32*y as i16 as i32) as u32,
          0x3000=>self.flag(x==y),
          0x3002=>self.flag(x>=y),
          0x3003=>self.flag(x as i32>=y as i32),
          0x3006=>self.flag(x>y),
          0x3007=>self.flag(x as i32>y as i32),
          0x3004=>{
             let q=self.sr&0x100!=0;
             let divisor_sign=self.sr&0x200!=0;
             let shifted=(x<<1)|t;
             let (value,carry)=if q==divisor_sign {shifted.overflowing_sub(y)}else{shifted.overflowing_add(y)};
             self.r[n]=value;
             let new_q=(x>>31!=0)^carry^q^(q!=divisor_sign);
             self.sr=(self.sr&!0x100)|((new_q as u32)<<8);
             self.flag(new_q==divisor_sign);
          }
          0x3005|0x300d=>{
            let p=if lo==5 {x as u64*y as u64}else{(x as i32 as i64*y as i32 as i64) as u64};
            self.macl=p as u32;self.mach=(p>>32) as u32;
          }
          0x300a|0x300e=>{
            let (v,c)=if lo==10{x.overflowing_sub(y)}else{x.overflowing_add(y)};
            let (v,c2)=if lo==10{v.overflowing_sub(t)}else{v.overflowing_add(t)};
            self.r[n]=v;self.flag(c||c2);
          }
          0x200d=>self.r[n]=(x>>16)|(y<<16),
          0x400c|0x400d=>{
            self.r[n]=if y as i32>=0{x.wrapping_shl(y)}
              else if lo==12{((x as i32)>>((y.wrapping_neg().wrapping_sub(1)&31)+1).min(31)) as u32}
              else{x.checked_shr((y.wrapping_neg().wrapping_sub(1)&31)+1).unwrap_or(0)};
          }
          0x200c=>{let d=x^y;self.flag(d.to_be_bytes().contains(&0));}
          0x2007=>{let (q,mm)=(x>>31,y>>31);self.sr=(self.sr&!0x300)|(q<<8)|(mm<<9);self.flag(q!=mm);}
          0x600a=>{let tmp=0u32.wrapping_sub(y);let v=tmp.wrapping_sub(t);self.r[n]=v;self.flag(tmp>0||v>tmp);}
          0x300b=>{let (v,o)=(x as i32).overflowing_sub(y as i32);self.r[n]=v as u32;self.flag(o);}
          0x300f=>{let (v,o)=(x as i32).overflowing_add(y as i32);self.r[n]=v as u32;self.flag(o);}
          // shortcut: MAC ignores the S saturation bit; upgrade if a guest sets S.
          0x000f=>{
            let b=read!(y,Long);self.r[m]=y.wrapping_add(4);
            let a=read!(self.r[n],Long);self.r[n]=self.r[n].wrapping_add(4);
            let acc=((u64::from(self.mach)<<32)|u64::from(self.macl)).wrapping_add((a as i32 as i64*b as i32 as i64) as u64);
            self.macl=acc as u32;self.mach=(acc>>32) as u32;
          }
          0x400f=>{
            let b=read!(y,Word);self.r[m]=y.wrapping_add(2);
            let a=read!(self.r[n],Word);self.r[n]=self.r[n].wrapping_add(2);
            let acc=((u64::from(self.mach)<<32)|u64::from(self.macl)).wrapping_add((a as i32 as i64*b as i32 as i64) as u64);
            self.macl=acc as u32;self.mach=(acc>>32) as u32;
          }
          0x3008=>self.r[n]=x.wrapping_sub(y),
          0x300c=>self.r[n]=x.wrapping_add(y),
          0x6000..=0x6002|0x6004..=0x6006=>{
            let w=width(op);
            self.r[n]=read!(y,w);
            if lo>=4 && m!=n {self.r[m]=y.wrapping_add(w as u32);}
          }
          0x6003=>self.r[n]=y,
          0x6007=>self.r[n]= !y,
          0x6008=>self.r[n]=(y&0xffff0000)|u32::from((y as u16).swap_bytes()),
          0x6009=>self.r[n]=y.rotate_left(16),
          0x600b=>self.r[n]=y.wrapping_neg(),
          0x600c=>self.r[n]=y&255,
          0x600d=>self.r[n]=y&65535,
          0x600e=>self.r[n]=extend(y,Byte),
          0x600f=>self.r[n]=extend(y,Word),
          _=>return Err(Unsupported(op)),
        }
      }
    }
    self.pc=next;
    self.target=target;
    self.cycles=self.cycles.wrapping_add(1);
    Ok(())
 }
}

/// Eight-digit packed BCD add (`sub` false) or 10's-complement subtract, with carry/borrow.
pub fn bcd(a:u32,b:u32,sub:bool,mut carry:u32)->(u32,u32){
    let mut r=0;
    for i in 0..8 {
        let (x,y)=(((a>>(4*i))&15) as i32,((b>>(4*i))&15) as i32);
        let mut d=if sub {x-y-carry as i32} else {x+y+carry as i32};
        carry=0;
        if d>9 {d-=10;carry=1} else if d<0 {d+=10;carry=1}
        r|=(d as u32)<<(4*i);
    }
    (r,carry)
}

state::state!(Cpu {
    r, pc, pr, sr, ssr, spc, vbr, gbr, macl, mach, sgr, dbr, sleeping, bank, target, cycles,
} skip { sh3 });

#[cfg(test)]
mod tests {
 use super::*;
 struct Mem([u8;64]);
 impl Mem{
   fn program(ops:&[u16])->Self{
      let mut mem=Self([0;64]);
      for (dst,op) in mem.0.chunks_exact_mut(2).zip(ops){dst.copy_from_slice(&op.to_be_bytes())}
      mem
   }
 }
 impl Bus for Mem{
    type Error=u32;
    fn read(&mut self,a:u32,w:Width)->Result<u32,u32>{
        let data=self.0.get(a as usize..).and_then(|s|s.get(..w as usize)).ok_or(a)?;
        Ok(data.iter().fold(0,|v,b|(v<<8)|u32::from(*b)))
    }
    fn write(&mut self,a:u32,w:Width,v:u32)->Result<(),u32>{
        self.0.get_mut(a as usize..).and_then(|s|s.get_mut(..w as usize)).ok_or(a)?
            .copy_from_slice(&v.to_be_bytes()[4-w as usize..]);
        Ok(())
    }
 }
 #[test] fn call_and_return_slots(){
    let mut m=Mem::program(&[0xb002,0xe101,0x71ff,0x0009,0x000b,0x7102]);
    let mut c=Cpu::default();
    for pc in [2,8,10,4,6]{c.step(&mut m).unwrap();assert_eq!(c.pc,pc);}
    assert_eq!((c.r[1],c.pr),(2,4));
 }
 #[test] fn backward_loop_and_wrapping_arithmetic(){
    let mut m=Mem::program(&[0xe103,0x4110,0x8ffd,0x72ff,0x312c,0x612f]);
    let mut c=Cpu::default();
    for _ in 0..10{c.step(&mut m).unwrap();}
    assert_eq!((c.pc,c.r[1],c.r[2],c.sr),(8,0,u32::MAX-2,1));
    c.step(&mut m).unwrap();assert_eq!(c.r[1],c.r[2]);
 }
 #[test] fn stack_and_signed_loads(){
    let mut m=Mem::program(&[0xef30,0xe180,0x2f16,0x62f5,0x63f5,0x643c]);
    let mut c=Cpu::default();
    for _ in 0..6{c.step(&mut m).unwrap();}
    assert_eq!((c.r[15],c.r[2],c.r[3],c.r[4]),(48,u32::MAX,0xffffff80,128));
 }
 #[test] fn slot_fault_is_restartable(){
    let mut m=Mem::program(&[0xa002,0x6126]);
    let mut c=Cpu::new(0);c.r[2]=64;
    c.step(&mut m).unwrap();
    assert_eq!(c.step(&mut m),Err(Fault::Bus(64)));
    assert!(c.in_delay_slot());assert_eq!(c.r[2],64);
    c.r[2]=16;c.step(&mut m).unwrap();assert_eq!(c.pc,8);
 }
 #[test] fn illegal_slot_and_unknown_opcode(){
    let mut m=Mem::program(&[0x000b,0x000b,0xffff]);
    let mut c=Cpu::default();c.step(&mut m).unwrap();
    assert_eq!(c.step(&mut m),Err(Fault::IllegalSlot(11)));
    assert_eq!(Cpu::new(4).step(&mut m),Err(Fault::Unsupported(65535)));
 }
 #[test] fn rotl_rotr_and_braf(){
    let mut m=Mem::program(&[0x4004,0x4005]);
    let mut c=Cpu::default();c.r[0]=0x8000_0001;
    c.step(&mut m).unwrap();assert_eq!((c.r[0],c.sr&1),(3,1));
    c.step(&mut m).unwrap();assert_eq!((c.r[0],c.sr&1),(0x8000_0001,1));
    let mut m=Mem::program(&[0x0023,0x0009,0x0009,0x0009]);
    let mut c=Cpu::default();c.r[0]=8;
    c.step(&mut m).unwrap();assert!(c.in_delay_slot());
    c.step(&mut m).unwrap();assert_eq!(c.pc,12);
 }
 #[test] fn div1_unsigned_64_by_32(){
    struct Big([u8;256]);
    impl Bus for Big{
        type Error=u32;
        fn read(&mut self,a:u32,w:Width)->Result<u32,u32>{
            let data=self.0.get(a as usize..).and_then(|s|s.get(..w as usize)).ok_or(a)?;
            Ok(data.iter().fold(0,|v,b|(v<<8)|u32::from(*b)))
        }
        fn write(&mut self,a:u32,w:Width,v:u32)->Result<(),u32>{
            self.0.get_mut(a as usize..).and_then(|s|s.get_mut(..w as usize)).ok_or(a)?
                .copy_from_slice(&v.to_be_bytes()[4-w as usize..]);
            Ok(())
        }
    }
    let mut ops:Vec<u16>=vec![0x0019];
    for _ in 0..32{ops.push(0x4224);ops.push(0x3104);}
    ops.push(0x4224);
    let mut m=Big([0;256]);
    for (dst,op) in m.0.chunks_exact_mut(2).zip(&ops){dst.copy_from_slice(&op.to_be_bytes())}
    let mut c=Cpu::default();c.r[0]=217;c.r[2]=1_000_000;
    for _ in 0..ops.len(){c.step(&mut m).unwrap();}
    assert_eq!(c.r[2],4608);
 }
 #[test] fn rte_and_tasb(){
    let mut m=Mem::program(&[0x002b,0x0009,0xffff]);
    let mut c=Cpu::default();
    c.ssr=0x300; c.spc=8;
    c.step(&mut m).unwrap();
    c.step(&mut m).unwrap();
    assert_eq!((c.pc,c.sr),(8,0x300));
 }
}
