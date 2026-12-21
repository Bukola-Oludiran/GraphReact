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


inputs = [[10], [19], [32], [1], [1000000], [987654321], [987654320], [999999], [987654319], [2], [987654322], [999998], [1000001], [987654323], [4], [3], [1000002], [1000003], [987654324], [True], [987654318], [1000005], [1000004], [40], [987654325], [999997], [39], [1000006], [1000007], [999996], [999995], [42], [1000008], [987654326], [987654317], [987654327], [987654316], [38], [9], [11], [8], [12], [999994], [70], [7], [37], [5], [69], [36], [1000009], [987654315], [999993], [35], [34], [13], [41], [6], [43], [1000010], [33], [987654328], [44], [987654329], [45], [14], [71], [999992], [1000011], [1000012], [987654314], [1000013], [68], [72], [1000014], [77], [78], [67], [66], [73], [47], [48], [987654312], [91], [79], [15], [65], [987654330], [987654331], [987654332], [987654311], [49], [46], [987654313], [1000015], [64], [16], [90], [31], [80], [74], [987654333], [999991], [50], [63]]
results = [8, 16, 32, 1, 524288, 536870912, 536870912, 524288, 536870912, 2, 536870912, 524288, 524288, 536870912, 4, 2, 524288, 524288, 536870912, 1, 536870912, 524288, 524288, 32, 536870912, 524288, 32, 524288, 524288, 524288, 524288, 32, 524288, 536870912, 536870912, 536870912, 536870912, 32, 8, 8, 8, 8, 524288, 64, 4, 32, 4, 64, 32, 524288, 536870912, 524288, 32, 32, 8, 32, 4, 32, 524288, 32, 536870912, 32, 536870912, 32, 8, 64, 524288, 524288, 524288, 536870912, 524288, 64, 64, 524288, 64, 64, 64, 64, 64, 32, 32, 536870912, 64, 64, 8, 64, 536870912, 536870912, 536870912, 536870912, 32, 32, 536870912, 524288, 64, 16, 64, 16, 64, 64, 536870912, 524288, 32, 32]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(highest_Power_of_2(*inp), exp, 0)
