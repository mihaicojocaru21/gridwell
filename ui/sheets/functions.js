// What each function does, for the list while typing and the Insert function dialog. One line each: name(arguments) what it does.
const FUNCTIONS = {}, CATEGORIES = [];
for (const block of `
Maths
SUM(number1, [number2], …) Adds numbers
SUMIF(range, criteria, [sum_range]) Adds the cells that meet a condition
SUMIFS(sum_range, criteria_range1, criteria1, …) Adds the cells that meet several conditions
SUMPRODUCT(array1, [array2], …) Multiplies matching cells and adds the results
SUBTOTAL(function_num, ref1, …) Works out a total of the visible rows of a list; 9 adds, 1 averages
AGGREGATE(function_num, options, ref1, …) Works out a total that can skip errors and hidden rows
PRODUCT(number1, …) Multiplies numbers
ROUND(number, num_digits) Rounds to a number of digits
ROUNDUP(number, num_digits) Rounds away from zero
ROUNDDOWN(number, num_digits) Rounds towards zero
TRUNC(number, [num_digits]) Cuts off the decimals
INT(number) Rounds down to a whole number
MROUND(number, multiple) Rounds to the nearest multiple
CEILING(number, significance) Rounds up to a multiple
FLOOR(number, significance) Rounds down to a multiple
CEILING.MATH(number, [significance], [mode]) Rounds up to a multiple
FLOOR.MATH(number, [significance], [mode]) Rounds down to a multiple
EVEN(number) Rounds up to an even number
ODD(number) Rounds up to an odd number
ABS(number) Removes the sign of a number
SIGN(number) Gives 1, 0 or -1 for the sign of a number
SQRT(number) Square root
SQRTPI(number) Square root of a number times pi
POWER(number, power) Raises a number to a power
EXP(number) Raises e to a power
LN(number) Natural logarithm
LOG(number, [base]) Logarithm to a base, 10 if left out
LOG10(number) Logarithm to base 10
MOD(number, divisor) What is left after a division
QUOTIENT(numerator, denominator) The whole part of a division
PI() The number pi
GCD(number1, …) Greatest common divisor
LCM(number1, …) Least common multiple
FACT(number) Factorial
COMBIN(number, number_chosen) Ways to choose items, in any order
PERMUT(number, number_chosen) Ways to choose items, in a set order
RAND() A random number from 0 to 1
RANDBETWEEN(bottom, top) A random whole number between two numbers
RANDARRAY([rows], [columns], [min], [max], [whole]) A block of random numbers
SEQUENCE(rows, [columns], [start], [step]) A list of numbers in order
SUMSQ(number1, …) Adds the squares of numbers
SIN(number) Sine of an angle in radians
COS(number) Cosine of an angle in radians
TAN(number) Tangent of an angle in radians
ASIN(number) Angle that has this sine
ACOS(number) Angle that has this cosine
ATAN(number) Angle that has this tangent
ATAN2(x_num, y_num) Angle to a point
SINH(number) Hyperbolic sine
COSH(number) Hyperbolic cosine
TANH(number) Hyperbolic tangent
DEGREES(angle) Turns radians into degrees
RADIANS(angle) Turns degrees into radians
ROMAN(number, [form]) Writes a number in Roman numerals
ARABIC(text) Reads Roman numerals
BASE(number, radix, [min_length]) Writes a number in another base
DECIMAL(text, radix) Reads a number in another base
MMULT(array1, array2) Multiplies two matrices
ACOSH(number) Inverse hyperbolic cosine
ASINH(number) Inverse hyperbolic sine
ATANH(number) Inverse hyperbolic tangent
ACOT(number) Inverse cotangent
COT(angle) Cotangent
CSC(angle) Cosecant
SEC(angle) Secant
COMBINA(number, number_chosen) Number of combinations when items can repeat
FACTDOUBLE(number) Double factorial
MULTINOMIAL(number1, …) Multinomial of numbers
MDETERM(array) Determinant of a matrix
MINVERSE(array) Inverse of a matrix
MUNIT(dimension) Unit matrix of this size
SERIESSUM(x, n, m, coefficients) Sum of a power series
SUMX2MY2(array_x, array_y) Adds the differences of the squares of matching cells
SUMX2PY2(array_x, array_y) Adds the sums of the squares of matching cells
SUMXMY2(array_x, array_y) Adds the squares of the differences of matching cells
ISO.CEILING(number, [significance]) Rounds up to a multiple, whatever the sign
Statistics
AVERAGE(number1, …) Average of numbers
AVERAGEA(value1, …) Average, with text as 0 and TRUE as 1
AVERAGEIF(range, criteria, [average_range]) Average of the cells that meet a condition
AVERAGEIFS(average_range, criteria_range1, criteria1, …) Average of the cells that meet several conditions
COUNT(value1, …) Counts the cells with numbers
COUNTA(value1, …) Counts the cells that are not empty
COUNTBLANK(range) Counts the empty cells
COUNTIF(range, criteria) Counts the cells that meet a condition
COUNTIFS(criteria_range1, criteria1, …) Counts the cells that meet several conditions
MIN(number1, …) Smallest number
MAX(number1, …) Largest number
MINIFS(min_range, criteria_range1, criteria1, …) Smallest number that meets the conditions
MAXIFS(max_range, criteria_range1, criteria1, …) Largest number that meets the conditions
MEDIAN(number1, …) The middle number
MODE(number1, …) The most common number
MODE.SNGL(number1, …) The most common number
LARGE(array, k) The k-th largest number
SMALL(array, k) The k-th smallest number
RANK(number, ref, [order]) Position of a number in a list
RANK.EQ(number, ref, [order]) Position of a number in a list
RANK.AVG(number, ref, [order]) Position of a number, averaged for ties
PERCENTILE(array, k) The value below which a share of the numbers lie
PERCENTILE.INC(array, k) Percentile, with 0 and 1 allowed
PERCENTILE.EXC(array, k) Percentile, without 0 and 1
QUARTILE(array, quart) Quartile of the numbers
QUARTILE.INC(array, quart) Quartile, ends included
QUARTILE.EXC(array, quart) Quartile, ends left out
PERCENTRANK(array, x, [significance]) Position of a value as a percentage
PERCENTRANK.INC(array, x, [significance]) Position of a value as a percentage
TRIMMEAN(array, percent) Average without the most extreme numbers
STDEV(number1, …) Standard deviation of a sample
STDEV.S(number1, …) Standard deviation of a sample
STDEV.P(number1, …) Standard deviation of a whole population
STDEVP(number1, …) Standard deviation of a whole population
VAR(number1, …) Variance of a sample
VAR.S(number1, …) Variance of a sample
VAR.P(number1, …) Variance of a whole population
VARP(number1, …) Variance of a whole population
GEOMEAN(number1, …) Geometric mean
HARMEAN(number1, …) Harmonic mean
AVEDEV(number1, …) Average distance from the average
DEVSQ(number1, …) Sum of squared distances from the average
SKEW(number1, …) How lopsided the numbers are
KURT(number1, …) How peaked the numbers are
CORREL(array1, array2) How closely two lists move together
PEARSON(array1, array2) How closely two lists move together
RSQ(known_ys, known_xs) How well a straight line fits
SLOPE(known_ys, known_xs) Slope of the best straight line
INTERCEPT(known_ys, known_xs) Where the best straight line crosses the axis
COVAR(array1, array2) Covariance of a population
COVARIANCE.P(array1, array2) Covariance of a population
COVARIANCE.S(array1, array2) Covariance of a sample
FORECAST(x, known_ys, known_xs) Predicts a value from a straight line
FORECAST.LINEAR(x, known_ys, known_xs) Predicts a value from a straight line
FREQUENCY(data_array, bins_array) Counts how many numbers fall in each band
NORM.DIST(x, mean, standard_dev, cumulative) Normal distribution
NORMDIST(x, mean, standard_dev, cumulative) Normal distribution
NORM.S.DIST(z, cumulative) Standard normal distribution
NORMSDIST(z) Standard normal distribution
NORM.INV(probability, mean, standard_dev) Value at a probability of the normal distribution
NORMINV(probability, mean, standard_dev) Value at a probability of the normal distribution
NORM.S.INV(probability) Value at a probability of the standard normal distribution
NORMSINV(probability) Value at a probability of the standard normal distribution
STANDARDIZE(x, mean, standard_dev) How many standard deviations a value is from the average
TREND(known_ys, [known_xs], [new_xs], [const]) Values on the straight line through the data
GROWTH(known_ys, [known_xs], [new_xs], [const]) Values on the growth curve through the data
LINEST(known_ys, [known_xs], [const], [stats]) Slopes and intercept of the best straight line
LOGEST(known_ys, [known_xs], [const], [stats]) Factors of the best growth curve
STEYX(known_ys, known_xs) Typical error of the line through the data
MAXA(value1, …) Largest value, counting TRUE as 1 and text as 0
MINA(value1, …) Smallest value, counting TRUE as 1 and text as 0
STDEVA(value1, …) Spread of a sample, counting text as 0
STDEVPA(value1, …) Spread of everything, counting text as 0
VARA(value1, …) Variance of a sample, counting text as 0
VARPA(value1, …) Variance of everything, counting text as 0
MODE.MULT(number1, …) All the most frequent numbers
SKEW.P(number1, …) How lopsided all the numbers are
PERCENTRANK.EXC(array, x, [significance]) Rank as a part of the whole, without 0 and 1
PERMUTATIONA(number, number_chosen) Number of orders when items can repeat
CONFIDENCE.NORM(alpha, standard_dev, size) Half the width of a confidence range
CONFIDENCE.T(alpha, standard_dev, size) Half the width of a confidence range for a small sample
T.DIST(x, deg_freedom, cumulative) Student's t-distribution
T.DIST.2T(x, deg_freedom) Student's t-distribution, both tails
T.DIST.RT(x, deg_freedom) Student's t-distribution, right tail
T.INV(probability, deg_freedom) Inverse of the t-distribution
T.INV.2T(probability, deg_freedom) Inverse of the t-distribution, both tails
T.TEST(array1, array2, tails, type) How likely two samples have the same average
Z.TEST(array, x, [sigma]) How likely a sample average is larger
CHISQ.DIST(x, deg_freedom, cumulative) Chi-squared distribution
CHISQ.DIST.RT(x, deg_freedom) Chi-squared distribution, right tail
CHISQ.INV(probability, deg_freedom) Inverse of the chi-squared distribution
CHISQ.INV.RT(probability, deg_freedom) Inverse of the chi-squared distribution, right tail
CHISQ.TEST(actual_range, expected_range) How well counts match what was expected
F.DIST(x, deg_freedom1, deg_freedom2, cumulative) F-distribution
F.DIST.RT(x, deg_freedom1, deg_freedom2) F-distribution, right tail
F.INV(probability, deg_freedom1, deg_freedom2) Inverse of the F-distribution
F.INV.RT(probability, deg_freedom1, deg_freedom2) Inverse of the F-distribution, right tail
BINOM.DIST(number_s, trials, probability_s, cumulative) Chance of a number of successes
BINOM.INV(trials, probability_s, alpha) Successes needed to reach a chance
NEGBINOM.DIST(number_f, number_s, probability_s, cumulative) Chance of failures before the successes
HYPGEOM.DIST(sample_s, number_sample, population_s, number_pop, cumulative) Chance of successes in a sample without putting back
POISSON.DIST(x, mean, cumulative) Chance of a number of events
EXPON.DIST(x, lambda, cumulative) Exponential distribution
GAMMA.DIST(x, alpha, beta, cumulative) Gamma distribution
BETA.DIST(x, alpha, beta, cumulative, [A], [B]) Beta distribution
WEIBULL.DIST(x, alpha, beta, cumulative) Weibull distribution
LOGNORM.DIST(x, mean, standard_dev, cumulative) Lognormal distribution
GAMMA(number) Gamma function
GAMMALN(x) Natural logarithm of the gamma function
GAUSS(z) Chance between the average and z standard deviations
PHI(x) Height of the standard normal curve
FISHER(x) Fisher transformation
FISHERINV(y) Inverse of the Fisher transformation
Logical
IF(logical_test, value_if_true, [value_if_false]) Gives one value if a test is true and another if not
IFS(logical_test1, value1, …) Gives the value of the first test that is true
IFERROR(value, value_if_error) Gives another value if a formula has an error
IFNA(value, value_if_na) Gives another value if nothing was found
SWITCH(expression, value1, result1, …, [default]) Matches a value against a list and gives its result
AND(logical1, …) TRUE if every test is true
OR(logical1, …) TRUE if any test is true
XOR(logical1, …) TRUE if an odd number of tests are true
NOT(logical) Turns TRUE into FALSE and back
TRUE() The value TRUE
FALSE() The value FALSE
LET(name1, value1, …, calculation) Names a value to use inside one formula
LAMBDA([parameter1, …], calculation) Makes a function of your own; give it a name to use it anywhere
MAP(array1, …, lambda) Works out each value of a range with a LAMBDA
REDUCE([initial_value], array, lambda) Goes through a range and keeps one result
SCAN([initial_value], array, lambda) Goes through a range and shows the result at each step
BYROW(array, lambda) One result for each row
BYCOL(array, lambda) One result for each column
MAKEARRAY(rows, cols, lambda) Fills an area worked out from its row and column numbers
Lookup
XLOOKUP(lookup_value, lookup_array, return_array, [if_not_found], [match_mode], [search_mode]) Finds a value in one list and gives the matching item of another
VLOOKUP(lookup_value, table_array, col_index_num, [range_lookup]) Finds a row by its first column; use FALSE for an exact match
HLOOKUP(lookup_value, table_array, row_index_num, [range_lookup]) Finds a column by its first row
LOOKUP(lookup_value, lookup_vector, [result_vector]) Finds a value in a sorted list
INDEX(array, row_num, [column_num]) The value at a position in a range
MATCH(lookup_value, lookup_array, [match_type]) Position of a value in a list; use 0 for an exact match
XMATCH(lookup_value, lookup_array, [match_mode], [search_mode]) Position of a value in a list
CHOOSE(index_num, value1, …) Picks a value by its number
OFFSET(reference, rows, cols, [height], [width]) A range some distance away from a cell
INDIRECT(ref_text, [a1]) The cell named by a text
ADDRESS(row_num, column_num, [abs_num], [a1], [sheet_text]) Writes the name of a cell
ROW([reference]) Row number
COLUMN([reference]) Column number
ROWS(array) Number of rows
COLUMNS(array) Number of columns
SHEET() Number of this sheet
SHEETS() Number of sheets
HYPERLINK(link_location, [friendly_name]) A link to a web page
TRANSPOSE(array) Turns rows into columns
FILTER(array, include, [if_empty]) The rows that meet a condition
SORT(array, [sort_index], [sort_order], [by_col]) A sorted copy of a range; -1 sorts downwards
SORTBY(array, by_array1, [sort_order1], …) A copy sorted by another list
UNIQUE(array, [by_col], [exactly_once]) The different values of a list
TAKE(array, rows, [columns]) The first rows or columns
DROP(array, rows, [columns]) Everything but the first rows or columns
VSTACK(array1, …) Puts ranges under each other
HSTACK(array1, …) Puts ranges next to each other
CHOOSECOLS(array, col_num1, …) Picks columns of a range
CHOOSEROWS(array, row_num1, …) Picks rows of a range
TOCOL(array, [ignore]) Turns a range into one column
TOROW(array, [ignore]) Turns a range into one row
FORMULATEXT(reference) Shows the formula of a cell as text
EXPAND(array, rows, [columns], [pad_with]) Makes an area larger
WRAPROWS(vector, wrap_count, [pad_with]) Breaks a list into rows
WRAPCOLS(vector, wrap_count, [pad_with]) Breaks a list into columns
AREAS(reference) How many areas a reference has
Text
CONCAT(text1, …) Joins texts
CONCATENATE(text1, …) Joins texts
TEXTJOIN(delimiter, ignore_empty, text1, …) Joins texts with something between them
TEXT(value, format_text) Writes a number in a format, such as "0.00"
LEFT(text, [num_chars]) The first characters of a text
RIGHT(text, [num_chars]) The last characters of a text
MID(text, start_num, num_chars) Characters from the middle of a text
LEN(text) Number of characters
UPPER(text) Capital letters
LOWER(text) Small letters
PROPER(text) A capital letter for each word
TRIM(text) Removes extra spaces
CLEAN(text) Removes characters that cannot be printed
SUBSTITUTE(text, old_text, new_text, [instance_num]) Replaces one text with another
REPLACE(old_text, start_num, num_chars, new_text) Replaces characters by position
FIND(find_text, within_text, [start_num]) Position of a text, capitals matter
SEARCH(find_text, within_text, [start_num]) Position of a text, capitals do not matter
REPT(text, number_times) Repeats a text
VALUE(text) Turns text into a number
NUMBERVALUE(text, [decimal_separator], [group_separator]) Turns text into a number with your separators
TEXTBEFORE(text, delimiter, [instance_num]) The text before a separator
TEXTAFTER(text, delimiter, [instance_num]) The text after a separator
TEXTSPLIT(text, col_delimiter, [row_delimiter]) Splits a text into cells
FIXED(number, [decimals], [no_commas]) Writes a number with set decimals
DOLLAR(number, [decimals]) Writes a number as money
CHAR(number) The character with a code
CODE(text) The code of a character
UNICHAR(number) The Unicode character with a code
UNICODE(text) The Unicode code of a character
EXACT(text1, text2) TRUE if two texts are the same, capitals included
T(value) Gives text and leaves out the rest
ARRAYTOTEXT(array, [format]) Writes a whole range as text
VALUETOTEXT(value, [format]) Writes a value as text
Date and time
TODAY() Today's date
NOW() The date and time now
DATE(year, month, day) Makes a date
TIME(hour, minute, second) Makes a time
YEAR(serial_number) Year of a date
MONTH(serial_number) Month of a date
DAY(serial_number) Day of a date
HOUR(serial_number) Hour of a time
MINUTE(serial_number) Minute of a time
SECOND(serial_number) Second of a time
WEEKDAY(serial_number, [return_type]) Day of the week as a number; use 2 to start on Monday
WEEKNUM(serial_number, [return_type]) Week of the year
ISOWEEKNUM(date) Week of the year by the ISO rule
EDATE(start_date, months) The same day some months later
EOMONTH(start_date, months) The last day of a month
DAYS(end_date, start_date) Days between two dates
DAYS360(start_date, end_date, [method]) Days between two dates in a 360-day year
DATEDIF(start_date, end_date, unit) Time between dates in "Y", "M" or "D"
YEARFRAC(start_date, end_date, [basis]) Part of a year between two dates
NETWORKDAYS(start_date, end_date, [holidays]) Working days between two dates
WORKDAY(start_date, days, [holidays]) The date some working days later
DATEVALUE(date_text) Turns text into a date
TIMEVALUE(time_text) Turns text into a time
NETWORKDAYS.INTL(start_date, end_date, [weekend], [holidays]) Working days between dates, with your own weekend
WORKDAY.INTL(start_date, days, [weekend], [holidays]) The date some working days away, with your own weekend
Financial
PMT(rate, nper, pv, [fv], [type]) Payment for a loan
IPMT(rate, per, nper, pv, [fv], [type]) Interest part of one payment
PPMT(rate, per, nper, pv, [fv], [type]) Part of one payment that repays the loan
PV(rate, nper, pmt, [fv], [type]) What future payments are worth today
FV(rate, nper, pmt, [pv], [type]) What savings will be worth
NPER(rate, pmt, pv, [fv], [type]) Number of payments
RATE(nper, pmt, pv, [fv], [type], [guess]) Interest rate for each period
CUMIPMT(rate, nper, pv, start_period, end_period, type) Interest paid between two payments
CUMPRINC(rate, nper, pv, start_period, end_period, type) Loan repaid between two payments
NPV(rate, value1, …) Present value of a series of payments
IRR(values, [guess]) Rate of return of a series of payments
MIRR(values, finance_rate, reinvest_rate) Rate of return with separate rates
XNPV(rate, values, dates) Present value of payments on given dates
XIRR(values, dates, [guess]) Rate of return of payments on given dates
SLN(cost, salvage, life) Depreciation, the same each year
SYD(cost, salvage, life, per) Depreciation by sum of years
DDB(cost, salvage, life, period, [factor]) Depreciation by double declining balance
EFFECT(nominal_rate, npery) Yearly rate with compounding
NOMINAL(effect_rate, npery) Yearly rate without compounding
VDB(cost, salvage, life, start_period, end_period, [factor], [no_switch]) Declining-balance loss of value between two times
RRI(nper, pv, fv) Interest rate for the growth of an investment
PDURATION(rate, pv, fv) Periods an investment needs to reach a value
FVSCHEDULE(principal, schedule) Future value with changing interest rates
ISPMT(rate, per, nper, pv) Interest paid with equal repayments
DOLLARDE(fractional_dollar, fraction) Turns a price written as a fraction into a decimal one
DOLLARFR(decimal_dollar, fraction) Turns a decimal price into one written as a fraction
Information
ISBLANK(value) TRUE for an empty cell
ISNUMBER(value) TRUE for a number
ISTEXT(value) TRUE for text
ISNONTEXT(value) TRUE for anything but text
ISLOGICAL(value) TRUE for TRUE or FALSE
ISERROR(value) TRUE for any error
ISERR(value) TRUE for any error but #N/A
ISNA(value) TRUE for #N/A
ISEVEN(number) TRUE for an even number
ISODD(number) TRUE for an odd number
ISREF(value) TRUE for a cell name
ISFORMULA(reference) TRUE if the cell has a formula
ERROR.TYPE(error_val) Number of an error
TYPE(value) Number for the kind of value
N(value) Turns a value into a number
NA() The error #N/A, for values not yet known
CELL(info_type, [reference]) A fact about a cell, such as its address
Database
DSUM(database, field, criteria) Adds a column of the rows that meet the criteria
DAVERAGE(database, field, criteria) Average of a column of the rows that meet the criteria
DCOUNT(database, field, criteria) Counts the numbers in the rows that meet the criteria
DCOUNTA(database, field, criteria) Counts the filled cells in the rows that meet the criteria
DGET(database, field, criteria) The value of the only row that meets the criteria
DMAX(database, field, criteria) Largest value in the rows that meet the criteria
DMIN(database, field, criteria) Smallest value in the rows that meet the criteria
DPRODUCT(database, field, criteria) Multiplies the values in the rows that meet the criteria
DSTDEV(database, field, criteria) Spread of a sample in the rows that meet the criteria
DSTDEVP(database, field, criteria) Spread of everything in the rows that meet the criteria
DVAR(database, field, criteria) Variance of a sample in the rows that meet the criteria
DVARP(database, field, criteria) Variance of everything in the rows that meet the criteria
Engineering
CONVERT(number, from_unit, to_unit) Turns a measurement into another unit, such as "km" into "mi"
BIN2DEC(number) Binary number to decimal
BIN2HEX(number, [places]) Binary number to hexadecimal
BIN2OCT(number, [places]) Binary number to octal
DEC2BIN(number, [places]) Decimal number to binary
DEC2HEX(number, [places]) Decimal number to hexadecimal
DEC2OCT(number, [places]) Decimal number to octal
HEX2BIN(number, [places]) Hexadecimal number to binary
HEX2DEC(number) Hexadecimal number to decimal
HEX2OCT(number, [places]) Hexadecimal number to octal
OCT2BIN(number, [places]) Octal number to binary
OCT2DEC(number) Octal number to decimal
OCT2HEX(number, [places]) Octal number to hexadecimal
BITAND(number1, number2) The bits set in both numbers
BITOR(number1, number2) The bits set in either number
BITXOR(number1, number2) The bits set in one number only
BITLSHIFT(number, shift_amount) Moves the bits to the left
BITRSHIFT(number, shift_amount) Moves the bits to the right
DELTA(number1, [number2]) 1 if two numbers are equal
GESTEP(number, [step]) 1 if a number reaches a limit
ERF(lower_limit, [upper_limit]) Error function
ERFC(x) The rest of the error function`.trim().split('\n')) {
  const m = block.match(/^([A-Z0-9.]+)(\(.*?\)) (.*)$/);
  if (m) FUNCTIONS[m[1]] = { args: m[2], text: m[3], category: CATEGORIES.at(-1) }; else CATEGORIES.push(block);
}
