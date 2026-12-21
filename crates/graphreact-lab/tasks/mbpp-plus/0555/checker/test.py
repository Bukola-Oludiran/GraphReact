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


inputs = [[3], [5], [2], [0], [10], [100], [101], [99], [1], [102], [8], [4], [True], [False], [11], [9], [42], [7], [43], [103], [51], [6], [81], [82], [50], [52], [98], [12], [49], [97], [37], [41], [22], [26], [80], [40], [44], [13], [21], [46], [20], [96], [48], [45], [47], [53], [38], [79], [23], [25], [104], [19], [24], [95], [91], [78], [14], [36], [94], [39], [63], [93], [30], [62], [29], [77], [35], [90], [92], [28], [83], [89], [57], [18], [105], [61], [16], [15], [58], [27], [72], [56], [85], [33], [76], [73], [75], [59], [60], [17], [84], [55], [31], [74], [32], [88], [54], [87], [106], [64], [107], [108], [34]]
results = [30, 210, 6, 0, 2970, 25497450, 26527650, 24497550, 0, 27588756, 1260, 90, 0, 0, 4290, 1980, 814506, 756, 893970, 28681380, 1756950, 420, 11025720, 11577006, 1624350, 1897506, 23527350, 6006, 1499400, 22586256, 493506, 740460, 63756, 122850, 10494360, 671580, 979110, 8190, 53130, 1167480, 43890, 21673680, 1381800, 1070190, 1271256, 2046330, 548340, 9982440, 75900, 105300, 29806140, 35910, 89700, 20789040, 17518410, 9489480, 10920, 442890, 19931760, 607620, 4062240, 19101270, 215760, 3812256, 188790, 9015006, 396270, 16764930, 18297006, 164430, 12148710, 16036020, 2730756, 29070, 30963660, 3573990, 18360, 14280, 2925810, 142506, 6903756, 2545620, 13355370, 314160, 8558550, 7292700, 8119650, 3131130, 3347070, 23256, 12741330, 2370060, 245520, 7697850, 278256, 15331140, 2203740, 14649756, 32154570, 4324320, 33379506, 34639110, 353430]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(difference(*inp), exp, 0)
