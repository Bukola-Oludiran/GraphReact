class np:
    """What these tests use of numpy, where there is no numpy.

    The tests ask whether a value is an array, and whether two values
    are close. With no numpy no value is an array. Two numbers are close
    as numpy has it: when they are equal, or when neither is infinite
    and `|out - exp| <= atol + rtol * |exp|`. Two lists or tuples are
    close when they are as long as each other and close item by item.
    Nothing else is close. Where numpy would stretch one number over a
    list, or refuse a list whose rows differ in length, this does not.
    """

    ndarray = ()
    float64 = float32 = None

    @staticmethod
    def allclose(out, exp, rtol=1e-05, atol=1e-08):
        rows = (list, tuple)
        if isinstance(out, rows) and isinstance(exp, rows):
            return len(out) == len(exp) and all(
                np.allclose(one, other, rtol, atol) for one, other in zip(out, exp)
            )
        numbers = (bool, int, float, complex)
        if not (isinstance(out, numbers) and isinstance(exp, numbers)):
            return False
        if out == exp:
            return True
        infinite = float("inf")
        try:
            if abs(out) == infinite or abs(exp) == infinite:
                return False
            return abs(out - exp) <= atol + rtol * abs(exp)
        except OverflowError:
            return False
from math import inf

def is_floats(x) -> bool:
    # check if it is float; List[float]; Tuple[float]
    if isinstance(x, float):
        return True
    if isinstance(x, (list, tuple)):
        return all(isinstance(i, float) for i in x)
    if isinstance(x, np.ndarray):
        return x.dtype == np.float64 or x.dtype == np.float32
    return False


def assertion(out, exp, atol):
    if atol == 0 and is_floats(exp):
        atol = 1e-6
    if out != exp and atol != 0:
        assert np.allclose(out, exp, rtol=1e-07, atol=atol)
    else:
        assert out == exp, f"out: {out}, exp: {exp}"


inputs = [[1234], [51241], [321], [9], [9876543210], [112233445566], [111111], [112233445565], [111110], [112233445567], [10], [9876543211], [111112], [111109], [112233445568], [8], [9876543209], [11], [111113], [9876543208], [111108], [7], [6], [9876543206], [111114], [9876543207], [12], [111107], [5], [4], [3], [2], [112233445564], [9876543212], [1], [9876543213], [9876543205], [74], [9876543214], [0], [75], [111115], [76], [9876543204], [112233445569], [111106], [112233445570], [77], [111105], [72], [13], [9876543215], [112233445563], [112233445571], [73], [78], [112233445562], [9876543217], [79], [71], [111104], [111103], [70], [14], [9876543203], [69], [29], [30], [111102], [28], [68], [65], [111101], [52], [112233445572], [9876543216], [27], [15], [26], [91], [16], [31], [112233445573], [67], [32], [80], [17], [25], [111100], [53], [112233445574], [111099], [112233445561], [33], [92], [81], [9876543219], [112233445575], [112233445560], [66], [9876543218], [64], [54], [51], [111117], [63], [9876543202]]
results = [True, False, True, True, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, True, True, False, False, False, True, False, True, True, True, True, False, True, True, True, False, True, True, False, True, False, True, False, False, False, False, True, False, True, True, True, False, False, True, True, False, True, True, True, False, False, False, True, False, True, True, False, False, True, True, True, False, True, False, True, True, True, True, True, True, True, False, True, True, False, True, True, False, True, False, False, False, True, True, True, True, False, False, True, True, True, True, True, False, True, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(validate(*inp), exp, 0)
