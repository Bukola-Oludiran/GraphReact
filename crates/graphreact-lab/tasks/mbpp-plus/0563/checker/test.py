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


inputs = [['"Python", "PHP", "Java"'], ['"python","program","language"'], ['"red","blue","green","yellow"'], ['This is a test input.'], ['"red" "blue" "green" "yellow" "red" "blue" "green" "yellow"'], [''], ['"This is a "complex" input with nested "quotes" inside a string"'], ['""""""""""'], ['"This is a "nested"" input string."'], ['withtt'], ['Th.is is a test input.'], ['Th.is tis a test input.'], ['"nested""'], ['"red" "blue" "green" "yellow" "red" "blue" "green" "yeltestlow"'], ['"yeltestlow"'], ['This is a tesnt input.'], ['Th.is tis a test inpTut.'], ['"""""inside"""""'], ['is'], ['"red" "blue" "green" "yellow" "red" "blue" "green" e"yeltestlow"'], ['"red" "blue" "green" "yellow" "red"e "blue" "green" "yeltestlow"'], ['i"""""inside""""""nested""s'], ['""tesnt""""""""'], ['"testlow"'], ['"red" "blue" "green" "yow"'], ['"string"yeltestlow"'], ['This is withtt input.'], ['"red" "bluetesnt" "green" "yellow" "red" "blue" "green" "yellow"'], ['nested'], ['"bluetesnt"Th.is'], ['Th.is tis a test inputinpTut..'], ['""tesnt"""""""""'], ['"red" "blue" "grinpTut.een" "yow"'], ['i""""is"inside""""""nested""s'], ['"red" "blue" "green" "yellow" "red""yellow" "blue" "green" e"yeltestlow"'], ['Th"red"ut.'], ['"green"'], [' This is a test input.'], ['AuCeUjnbN'], ['Te"yeltestlow"h.is tis a utinpTut..'], ['"red" "blue" "green" "yellow" "red" "blue" "green"""tesnt""""""""" "yello"w"'], ['Te"yeltestlow"h.iis tis a utinpTut..'], ['Th.is tis a test iTnpTut.'], ['l"complex"CWE'], ['"yeltetisstlow"'], ['Te"yeltestlow"h.iis tis a utinpTut"..'], ['Th.is is a test input .'], ['"yTe"yeltestlow"h.iiseltetisstlow"is'], ['"yTe"yisstlow"is'], ['"red" "blue" "green" "yellow" d" "blue" "green" '], ['"This is a "nested"" in put stringt."'], ['l"comple"x"CWE'], ['"yTe"yeltestlow"h.iiseltetl"complex"CWEisstlow"is'], ['a test input.'], ['""tes"nt"""""""""'], ['a'], ['stringt."'], ['"yetestlow"'], ['"yTe"yisstlow"yeltelstlow""is'], ['whith'], ['"red" "blue" "green" "yellow" "red" "blue"a test input.n" e"yeltestlow"'], ['"red" "blue" "blue" "green" '], ['"This is a "complex" input with nested "quotes" inside  a string"'], ['"This is a "nested"" input string."This is a "complex" input with nested "quotes" inside  a string"'], ['"quotes"'], ['"r"yow"ed" "blue" "grinpTut.een" "yow"'], ['""string."Thistesnt"""""""""'], ['"qThisuTh.is tis a test inpTut.tes"'], ['"red" "blue"tlow"'], ['Th.is tis a test i"green"npTuut.'], ['l"compl"ex""red" "blue" "green" "yellow" "red""yelllow" "blue" "green" e"yeltestlow"CWE'], ['"yTe"yeltestlow"h.iiseltetl"compThis is a test input.lex"CWEisstlow"is'], ['This is  a tesnt input.'], ['"greenn"'], ['"red" "blue" "green" ""string"yeltestlow"estlow"'], ['Th.iis'], ['"red" "blue" "grestring."Thisen" ""string"yeltestlow"testlow"'], ['""string"yeltestlow"estlow"'], ['""string"yeltestlow"testlow"'], ['This is  a tesnt inpuut.'], ['"string"tyeltestlTe"yeltestlow"h.iis tis a utinpTut..ow"'], ['"This is a "nested"" input string."This is a "complex" input with  nested "quotes" inside  a string"'], ['"red" "blue" "green" "yellow" "red" "blue" "green" "yeltesbtlow"'], ['"This'], ['"string"tyeltestlTe"yeltestlow"h.iis'], ['l"compl"ex"inpTut.tes""red" "blue" "green" "yellow" "red""yelllow" "blue" "gereen" e"yeltestlow"CWE'], ['"red" "blue" "green" "yellow" d"Th.is tis a test iTnpTut. "blue" "green" '], ['l"compwhithlex"CWE'], ['TTh.is tis a test iTnpTut.'], ['iutinpTut..s'], ['"yTe"yeltestlow"h.iiseltetl"compThis is a test input.lex"l"compl"ex"inpTut.tes""red"CWEisstlow"is'], ['string."This'], ['nesteThisd'], ['Te"yeltestlow"th.iis tis a utinpTtestut"..'], ['AuC"testlow"eUjnbN'], ['"red" "bluetesnt" "green" "yellow" "red" "blue" ""qThisuTh.isgreen" "yellow"'], ['tesnt'], [' This is a test input""tesnt"""""""".'], ['e"yeltestlow"CWE'], ['""qThisuTh.isgreen"'], ['"r"yow"ed" "blue" "grinpTut".een" "yow"'], ['""string"yeltestlowinput.lex"CWEisstlow"isow"'], ['inpu'], ['"quote"red" "blue" "green" "yellow" d"Th.is tis a test iTnpTut. "blue" "green" "'], ['ah"gres"Thisen" test input.'], ['iutinpi"""""inside""""""nested""s.s'], ['"grinpTut".een"'], ['"greenTTh.isn"'], ['"yTe"yeltestlo"red" "blue" "green" "yellow" "red" "blue" "green" "yeltesbtlow"low"is']]
results = [['Python', 'PHP', 'Java'], ['python', 'program', 'language'], ['red', 'blue', 'green', 'yellow'], [], ['red', 'blue', 'green', 'yellow', 'red', 'blue', 'green', 'yellow'], [], ['This is a ', ' input with nested ', ' inside a string'], ['', '', '', '', ''], ['This is a ', ''], [], [], [], ['nested'], ['red', 'blue', 'green', 'yellow', 'red', 'blue', 'green', 'yeltestlow'], ['yeltestlow'], [], [], ['', '', 'inside', '', ''], [], ['red', 'blue', 'green', 'yellow', 'red', 'blue', 'green', 'yeltestlow'], ['red', 'blue', 'green', 'yellow', 'red', 'blue', 'green', 'yeltestlow'], ['', '', 'inside', '', '', 'nested'], ['', '', '', '', ''], ['testlow'], ['red', 'blue', 'green', 'yow'], ['string'], [], ['red', 'bluetesnt', 'green', 'yellow', 'red', 'blue', 'green', 'yellow'], [], ['bluetesnt'], [], ['', '', '', '', ''], ['red', 'blue', 'grinpTut.een', 'yow'], ['', '', 'inside', '', '', 'nested'], ['red', 'blue', 'green', 'yellow', 'red', 'yellow', 'blue', 'green', 'yeltestlow'], ['red'], ['green'], [], [], ['yeltestlow'], ['red', 'blue', 'green', 'yellow', 'red', 'blue', 'green', '', '', '', '', '', ' ', 'w'], ['yeltestlow'], [], ['complex'], ['yeltetisstlow'], ['yeltestlow'], [], ['yTe', 'h.iiseltetisstlow'], ['yTe'], ['red', 'blue', 'green', 'yellow', ' ', ' '], ['This is a ', ''], ['comple'], ['yTe', 'h.iiseltetl', 'CWEisstlow'], [], ['', 'nt', '', '', '', ''], [], [], ['yetestlow'], ['yTe', 'yeltelstlow'], [], ['red', 'blue', 'green', 'yellow', 'red', 'blue', ' e'], ['red', 'blue', 'blue', 'green'], ['This is a ', ' input with nested ', ' inside  a string'], ['This is a ', '', 'This is a ', ' input with nested ', ' inside  a string'], ['quotes'], ['r', 'ed', 'blue', 'grinpTut.een', 'yow'], ['', 'Thistesnt', '', '', '', ''], ['qThisuTh.is tis a test inpTut.tes'], ['red', 'blue'], ['green'], ['compl', '', ' ', ' ', ' ', ' ', '', ' ', ' ', ' e'], ['yTe', 'h.iiseltetl', 'CWEisstlow'], [], ['greenn'], ['red', 'blue', 'green', '', 'yeltestlow'], [], ['red', 'blue', 'grestring.', ' ', 'string', 'testlow'], ['', 'yeltestlow'], ['', 'yeltestlow'], [], ['string', 'yeltestlow'], ['This is a ', '', 'This is a ', ' input with  nested ', ' inside  a string'], ['red', 'blue', 'green', 'yellow', 'red', 'blue', 'green', 'yeltesbtlow'], [], ['string', 'yeltestlow'], ['compl', 'inpTut.tes', 'red', 'blue', 'green', 'yellow', 'red', 'yelllow', 'blue', 'gereen', 'yeltestlow'], ['red', 'blue', 'green', 'yellow', 'Th.is tis a test iTnpTut. ', ' '], ['compwhithlex'], [], [], ['yTe', 'h.iiseltetl', 'l', 'ex', '', 'CWEisstlow'], [], [], ['yeltestlow'], ['testlow'], ['red', 'bluetesnt', 'green', 'yellow', 'red', 'blue', '', ' '], [], ['', '', '', '', ''], ['yeltestlow'], [''], ['r', 'ed', 'blue', 'grinpTut', ' '], ['', 'yeltestlowinput.lex', 'isow'], [], ['quote', ' ', ' ', ' ', ' d', 'blue', 'green'], ['gres'], ['', '', 'inside', '', '', 'nested'], ['grinpTut'], ['greenTTh.isn'], ['yTe', 'red', 'blue', 'green', 'yellow', 'red', 'blue', 'green', 'yeltesbtlow']]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(extract_values(*inp), exp, 0)
