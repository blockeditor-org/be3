use super::*;
use std::net::Ipv4Addr;

/// An address, which the format does not know, written as its four bytes.
#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct OctetsWire([u8; 4]);

impl Via<Ipv4Addr> for OctetsWire {
    fn to(value: &Ipv4Addr) -> Result<Self, Error> {
        Ok(OctetsWire(value.octets()))
    }
    fn into_value(self) -> Result<Ipv4Addr, Error> {
        Ok(Ipv4Addr::from(self.0))
    }
}

#[derive(Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct Host {
    #[schema(with = OctetsWire)]
    address: Ipv4Addr,
    /// A pointer-sized number, written as a u32: refused when it does not fit.
    #[schema(with = u32)]
    index: usize,
}

#[test]
fn a_field_travels_as_another_type() {
    let host = Host {
        address: Ipv4Addr::new(10, 0, 0, 1),
        index: 7,
    };
    let encoded = bytes(&host);
    assert_eq!(decode::<Host>(&encoded), Ok(host));
    let descriptor = Descriptor::of::<Host>();
    let Definition::Struct { fields, .. } =
        &descriptor.definitions["be_wasm_schema::tests::a_field_travels_as_another_type::Host"]
    else {
        panic!("a struct");
    };
    assert_eq!(fields[1].shape, Some(Shape::U32));
    assert_eq!(<u32 as Via<usize>>::to(&7), Ok(7));
    assert_eq!(
        <u32 as Via<usize>>::into_value(u32::MAX),
        Ok(u32::MAX as usize)
    );
    if usize::BITS > 32 {
        let wide = Host {
            address: Ipv4Addr::LOCALHOST,
            index: usize::MAX,
        };
        assert_eq!(kind(encode(&wide)), ErrorKind::OutOfRange);
    }
}
