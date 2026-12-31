//! Numbers in 16 bits, which is how graphics cards like to keep pictures. They hold about three
//! digits, plenty for one slice of a pass.

pub fn half(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let rest = bits & 0x7fff_ffff;
    // Too large for 16 bits, and small enough to round to zero.
    if rest >= 0x477f_e000 {
        return sign | 0x7bff;
    }
    if rest < 0x3880_0000 {
        let small = f32::from_bits(rest) * 16_777_216.0;
        return sign | (small + 0.5) as u16;
    }
    sign | ((rest - 0x3800_0000 + 0x1000) >> 13) as u16
}

pub fn full(v: u16) -> f32 {
    let (sign, rest) = ((v as u32 & 0x8000) << 16, v as u32 & 0x7fff);
    let size =
        if rest < 0x400 { rest as f32 / 16_777_216.0 } else { f32::from_bits((rest << 13) + 0x3800_0000) };
    f32::from_bits(size.to_bits() | sign)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_keep_three_digits() {
        for i in -4000..4000 {
            let v = (i as f32 / 250.0).exp() * if i % 2 == 0 { 1.0 } else { -1.0 };
            let back = full(half(v));
            let right = if v.abs() > 65504.0 { 65504.0f32.copysign(v) } else { v };
            assert!((back - right).abs() <= right.abs() / 2000.0 + 6e-8, "{v} came back as {back}");
        }
        assert_eq!(full(half(0.0)), 0.0);
    }
}
