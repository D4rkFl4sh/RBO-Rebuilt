"""Original synthetic x87 precision/rounding probes; no game input or execution."""
import struct
import evaluate_translators as evaluation


def fpu_cases():
    """Group: x87 observables. Store final value before testing guest CPU state."""
    result = [
        ('x87_one', bytes.fromhex('dbe3 d9ee d9e8 dec1 d91f c3'), []),
        # Exact extended intermediate: (2**53 + 1) - 2**53 == 1.
        ('x87_extended', bytes.fromhex('dbe3 6800004043 6a00 dd0424 d9e8 dec1 dd0424 dee9 d91f 83c408 c3'), []),
    ]
    for name, control in [('nearest',0x037F),('down',0x077F),('up',0x0B7F),('truncate',0x0F7F)]:
        code = bytes.fromhex('dbe3') + b'\x68' + struct.pack('<I',control)
        code += bytes.fromhex('d92c24 83c404 680000c03f d90424 db1f 83c404 c3')
        result.append(('x87_'+name,code,[]))
    return result


def checked_oracle(cases):
    """Group: independent expectations. Verify Unicorn before treating it as oracle."""
    result = original_oracle(cases)
    expected = dict(x87_one=0x3F800000,x87_extended=0x3F800000,
                    x87_nearest=2,x87_down=1,x87_up=2,x87_truncate=1)
    for name, value in expected.items():
        if result[name]['state']['memory'] != value:
            raise ValueError('Oracle disagrees with mathematical x87 expectation: '+name)
    return result


original_oracle = evaluation.oracle
if __name__=='__main__':
    evaluation.fixtures = fpu_cases
    evaluation.oracle = checked_oracle
    evaluation.main()
